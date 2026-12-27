// SPDX-License-Identifier: GPL-3.0-or-later

//! One run of one job: its links, its tool, and the finished video in the job folder. It knows
//! nothing of the queue, and when it returns nothing of it is left running.

mod finish;
mod probe;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref, StreamLink, WantedShow};
use moonreel_engine::{Engine, EngineError, link_choice};
use moonreel_storage::settings::{SettingsStore, SubtitleHandling};
use moonreel_storage::{Placing, SubtitleWarning};
use moonreel_tools::discovery::{self, Discovery};
use moonreel_tools::process::{Arg, Process, ProcessError, Processes, Program};
use tokio::fs;
use tokio::io::AsyncReadExt;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::DownloadError;
use crate::drivers::env::ToolEnv;
use crate::drivers::{Cause, Seen, Watched, ffmpeg, watch, ytdlp};
use crate::job::Tool;
use crate::parts::{Cut, Origin, Parts, VIDEO, folder_of};
use crate::progress::{FfmpegBlocks, Meter, Progress, Reading, fragments_named, parse_ytdlp};
use crate::store::JobStore;
use crate::subtitles::{self, Subtitles};
use crate::trash::Trash;

pub use finish::{FinishOrder, Gate, Replaced};
pub(crate) use finish::{size_of, take_back};
pub use probe::Lengths;

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_OUTPUT: usize = 256 * 1024;
/// What curl itself is told. The other limit is for a curl that does not listen.
const SUBTITLES_SECONDS: &str = "20";
const SUBTITLES_TIMEOUT: Duration = Duration::from_secs(25);

/// What a run is given.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub id: i64,
    /// Of the job. Tells it from one with the same number in an older database.
    pub created_at: i64,
    pub temp_dir: String,
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,
    /// How long an episode of the show usually is, in seconds.
    pub expected: Option<f64>,
}

/// What a run says while it lasts.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// The engine has found a link, whatever becomes of the job then.
    Answered,
    /// Now it downloads. None when an earlier run has done that, and only the container is left.
    Started(Option<Chosen>),
    /// The subtitles have been looked for.
    Subtitles(Option<SubtitleWarning>),
    Progress(Progress),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub tool: Tool,
    /// As the source writes it.
    pub quality: String,
}

pub type Tell = Box<dyn Fn(News) + Send + Sync>;

/// How a run ended.
#[derive(Debug)]
pub enum Outcome {
    /// The whole video is in the job folder.
    Downloaded {
        bytes: u64,
    },
    /// The file is in its place.
    Placed(Placing),
    /// What was to be put there is gone.
    NothingThere,
    /// It was asked to. What can be gone on with is still there.
    Stopped,
    Failed(DownloadError),
}

/// Does the work of a job. The queue is tested with one that only pretends to.
#[async_trait]
pub trait Runner: Send + Sync {
    /// Returns soon after `stop` fires, and leaves nothing running.
    async fn run(&self, order: Order, stop: CancellationToken, tell: Tell) -> Outcome;

    /// Puts what a run has downloaded in its place, on the same terms.
    async fn finish(&self, order: FinishOrder, stop: CancellationToken, gate: Gate) -> Outcome;
}

pub struct WorkerParts {
    pub engine: Arc<dyn Engine>,
    pub discovery: Arc<Discovery>,
    pub processes: Processes,
    pub settings: Arc<SettingsStore>,
    pub env: ToolEnv,
    /// Only read, to see which show a job is of.
    pub jobs: Arc<dyn JobStore>,
    pub trash: Arc<dyn Trash>,
}

pub struct Worker {
    parts: WorkerParts,
    /// Whether an ffmpeg checks the endings of segment names, by its path and age.
    picky: Mutex<HashMap<(PathBuf, Option<SystemTime>), bool>>,
}

/// Why a run did not get to its end.
enum End {
    Stopped,
    Failed(DownloadError),
}

impl From<DownloadError> for End {
    fn from(error: DownloadError) -> Self {
        Self::Failed(error)
    }
}

/// A run at work.
struct Run<'a> {
    parts: Parts,
    ffmpeg: PathBuf,
    expected: Option<f64>,
    /// Written into the folder whenever that was made empty.
    subtitles: Option<Subtitles>,
    stop: &'a CancellationToken,
    tell: Arc<Tell>,
}

impl Run<'_> {
    fn broken(&self, error: &io::Error) -> End {
        DownloadError::of_file(error, self.parts.folder()).into()
    }

    fn program(&self, program: &Path, args: Vec<Arg>, env: Env) -> Program {
        Program {
            program: program.to_owned(),
            args,
            env,
            folder: self.parts.folder().to_owned(),
        }
    }

    fn unfinished(&self) -> PathBuf {
        self.parts.folder().join(ffmpeg::UNFINISHED)
    }

    async fn put_subtitles(&self) -> Result<(), End> {
        match &self.subtitles {
            Some(found) => found.write(self.parts.folder()).await,
            None => Ok(()),
        }
        .map_err(|error| self.broken(&error))
    }

    /// Gives what ffmpeg has written the name of the video.
    async fn finish_file(&self) -> Result<(), End> {
        fs::rename(self.unfinished(), self.parts.folder().join(VIDEO))
            .await
            .map_err(|error| self.broken(&error))
    }

    /// What ffmpeg has begun is of no use, and may be large.
    async fn drop_unfinished(&self) {
        if let Err(error) = fs::remove_file(self.unfinished()).await
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(kind = ?error.kind(), "an unfinished file stays in a job folder");
        }
    }

    /// Why a tool that did not succeed has ended.
    fn failure(&self, tool: Tool, watched: &Watched) -> End {
        if self.stop.is_cancelled() {
            return End::Stopped;
        }
        let cause = watched.cause.or_else(|| match tool {
            Tool::YtDlp => None,
            Tool::Ffmpeg => Cause::of_ffmpeg(watched.ended.code?),
        });
        End::Failed(match cause {
            _ if watched.stalled => DownloadError::Stalled,
            Some(Cause::DiskFull) => DownloadError::DiskFull(None),
            Some(Cause::PermissionDenied) => DownloadError::PermissionDenied {
                path: self.parts.folder().to_string_lossy().into_owned(),
            },
            cause => DownloadError::ToolFailed {
                tool,
                exit_code: watched.ended.code,
                cause: Cause::text(cause),
            },
        })
    }
}

type Env = Vec<(std::ffi::OsString, std::ffi::OsString)>;

#[async_trait]
impl Runner for Worker {
    async fn run(&self, order: Order, stop: CancellationToken, tell: Tell) -> Outcome {
        match self.work(order, &stop, Arc::new(tell)).await {
            Ok(bytes) => Outcome::Downloaded { bytes },
            Err(End::Stopped) => Outcome::Stopped,
            Err(End::Failed(error)) => Outcome::Failed(error),
        }
    }

    async fn finish(&self, order: FinishOrder, stop: CancellationToken, gate: Gate) -> Outcome {
        match self.place(&order, &stop, gate).await {
            Ok(outcome) => outcome,
            Err(End::Stopped) => Outcome::Stopped,
            Err(End::Failed(error)) => Outcome::Failed(error),
        }
    }
}

/// The tool without which nothing can be downloaded, when it is not there. yt-dlp is only the
/// better way.
pub async fn missing_tool(discovery: &Discovery) -> Option<DownloadError> {
    let ffmpeg = discovery.look(discovery::Tool::Ffmpeg).await;
    let missing = ffmpeg.path().is_none();
    missing.then_some(DownloadError::ToolMissing(Tool::Ffmpeg))
}

impl Worker {
    pub fn new(parts: WorkerParts) -> Self {
        Self {
            parts,
            picky: Mutex::default(),
        }
    }

    async fn work(
        &self,
        order: Order,
        stop: &CancellationToken,
        tell: Arc<Tell>,
    ) -> Result<u64, End> {
        let missing = DownloadError::ToolMissing(Tool::Ffmpeg);
        let ffmpeg = self.find(discovery::Tool::Ffmpeg).await.ok_or(missing)?;
        if let Err(error) = fs::create_dir_all(&self.parts.env.scratch).await {
            return Err(DownloadError::of_file(&error, &self.parts.env.scratch).into());
        }
        let folder = folder_of(&order.temp_dir, order.id);
        let parts = Parts::open(folder.clone(), order.created_at)
            .await
            .map_err(|error| DownloadError::of_file(&error, &folder))?;
        let mut run = Run {
            parts,
            ffmpeg,
            expected: order.expected,
            subtitles: None,
            stop,
            tell,
        };

        // Stopped between the last fragment and the end of the run before.
        if run.parts.has_video().await {
            (run.tell)(News::Started(None));
            return self.give_container(&run).await;
        }

        let link = tokio::select! {
            link = self.link(&order) => link?,
            () = stop.cancelled() => return Err(End::Stopped),
        };
        (run.tell)(News::Answered);
        // Now, while the address is good. The finish then needs neither the engine nor a network.
        let (subtitles, warning) = self.subtitles(&run, &order, &link).await?;
        run.subtitles = subtitles;
        (run.tell)(News::Subtitles(warning));
        let ytdlp = match link.audio_url {
            Some(_) => None,
            None => self.find(discovery::Tool::YtDlp).await,
        };
        if let Some(ytdlp) = ytdlp
            && self.with_ytdlp(&run, &ytdlp, &link).await? == Fetched::Whole
        {
            return self.give_container(&run).await;
        }
        self.with_ffmpeg(&run, &link).await?;
        self.give_container(&run).await
    }

    /// Makes the folder ready for `tool` and says that it downloads now. True when there are parts
    /// to go on with.
    async fn begin(&self, run: &Run<'_>, link: &StreamLink, tool: Tool) -> Result<bool, End> {
        let prepared = run.parts.prepare(Origin::of(link, tool)).await;
        let resumes = prepared.map_err(|error| run.broken(&error))?;
        run.put_subtitles().await?;
        (run.tell)(News::Started(Some(Chosen {
            tool,
            quality: link.quality.clone(),
        })));
        Ok(resumes)
    }

    fn proxy(&self) -> String {
        self.parts.settings.current().proxy.clone()
    }

    async fn find(&self, tool: discovery::Tool) -> Option<PathBuf> {
        self.parts.discovery.look(tool).await.path().cloned()
    }

    /// Asks the engine, every time: an address is good for a while only.
    ///
    /// A resolve can reveal that the address was another show's. When the job was meant for its
    /// show all the same, it stays with it, and the links are those of the other one. The wrong
    /// address is gone then, so asking again leads elsewhere.
    async fn link(&self, order: &Order) -> Result<StreamLink, DownloadError> {
        let engine = &self.parts.engine;
        let failed = DownloadError::Engine;
        let mut show = order.anilist_id;
        for _ in 0..2 {
            let wanted = WantedShow::Anilist(show);
            let address = engine.source_ref(wanted, order.mode).await;
            let address = address.map_err(failed)?;
            let resolved = engine
                .resolve(Some(show), &address, &order.episode, order.mode)
                .await
                .map_err(failed)?;
            show = self.show_of(order).await?;
            if resolved.anilist_id.is_none_or(|found| found == show) {
                return link_choice::choose(&resolved.links, order.quality)
                    .map(|choice| choice.link.clone())
                    .ok_or(DownloadError::Engine(EngineError::NoValidSources));
            }
            tracing::info!(job = order.id, "the links are of another show");
        }
        Err(DownloadError::Engine(EngineError::ResultShifted))
    }

    /// The show of the job as it is stored now: a correction may have given it another one.
    async fn show_of(&self, order: &Order) -> Result<AnilistId, DownloadError> {
        let rows = self.parts.jobs.read().await?;
        let row = rows.iter().find(|row| row.id == order.id);
        // One that was cancelled meanwhile has no row.
        Ok(row.map_or(order.anilist_id, |row| row.anilist_id))
    }

    async fn with_ytdlp(
        &self,
        run: &Run<'_>,
        ytdlp: &Path,
        link: &StreamLink,
    ) -> Result<Fetched, End> {
        let mut resumes = self.begin(run, link, Tool::YtDlp).await?;
        let settings = self.parts.settings.current();
        let options = ytdlp::Options {
            link,
            connections: settings.downloads_fragments,
            speed_limit: settings.downloads_speed_limit,
        };
        loop {
            let program = run.program(
                ytdlp,
                ytdlp::args(&options),
                self.parts.env.for_ytdlp(&settings.proxy),
            );
            let had = run.parts.cut().await.filter(|_| resumes);
            let (watched, heard) = self.watch_ytdlp(run, program, link.hls, had).await?;
            let is_done = watched.is_success() && run.parts.has_video().await;
            let is_foreign = match heard.cut {
                Some(cut) => had.is_some_and(|had| had != cut),
                // Then nothing says that the parts were those of this stream.
                None => link.hls && resumes && is_done,
            };
            if is_foreign {
                tracing::info!("the stream is cut differently now, so the download starts over");
                // Also when the job was stopped meanwhile: the next run would take what is there.
                self.start_over(run, link).await?;
                if run.stop.is_cancelled() {
                    return Err(End::Stopped);
                }
                resumes = false;
                continue;
            }
            if is_done {
                return Ok(Fetched::Whole);
            }
            if heard.needs_ffmpeg && !run.stop.is_cancelled() {
                return Ok(Fetched::NeedsFfmpeg);
            }
            if resumes && !heard.moved && watched.cause == Some(Cause::NoData) {
                // It would say the same every time.
                self.start_over(run, link).await?;
            }
            return Err(run.failure(Tool::YtDlp, &watched));
        }
    }

    async fn start_over(&self, run: &Run<'_>, link: &StreamLink) -> Result<(), End> {
        let origin = Origin::of(link, Tool::YtDlp);
        let cleared = run.parts.start_over(origin).await;
        cleared.map_err(|error| run.broken(&error))?;
        run.put_subtitles().await
    }

    /// The subtitles of the link, fetched with the curl of the engine, which the source knows. That
    /// it does not work out costs the episode nothing.
    async fn subtitles(
        &self,
        run: &Run<'_>,
        order: &Order,
        link: &StreamLink,
    ) -> Result<(Option<Subtitles>, Option<SubtitleWarning>), End> {
        let Some(address) = &link.subtitle_url else {
            return Ok((None, None));
        };
        if order.subtitles == SubtitleHandling::None {
            return Ok((None, None));
        }
        let failed = (None, Some(SubtitleWarning::FetchFailed));
        let status = self.parts.engine.status();
        let Some(curl) = status.curl else {
            return Ok(failed);
        };
        let largest = subtitles::LARGEST.to_string();
        // Neither a file of the user's nor another protocol, whatever the source says.
        let mut args: Vec<Arg> = [
            "-q",
            "--globoff",
            "-sS",
            "-L",
            "--fail",
            "--max-time",
            SUBTITLES_SECONDS,
            "--max-filesize",
            &largest,
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
        ]
        .map(Arg::plain)
        .into();
        if let Some(agent) = status.user_agent {
            args.extend([Arg::plain("-A"), Arg::plain(agent)]);
        }
        if let Some(referer) = &link.referer {
            args.extend([Arg::plain("-e"), Arg::Stream(referer.clone())]);
        }
        if let Some(origin) = &link.origin {
            let header = format!("Origin: {origin}");
            args.extend([Arg::plain("-H"), Arg::Stream(header)]);
        }
        args.extend([Arg::plain("--url"), Arg::Stream(address.clone())]);
        let process = Process {
            program: curl,
            args,
            env: self.parts.env.for_ytdlp(&self.proxy()),
            folder: self.parts.env.scratch.clone(),
            timeout: SUBTITLES_TIMEOUT,
            output_limit: subtitles::LARGEST,
        };
        let fetched = self.parts.processes.run(process, run.stop).await;
        if run.stop.is_cancelled() {
            return Err(End::Stopped);
        }
        let read = match fetched {
            Ok(output) if output.code == Some(0) => Subtitles::read(&output.stdout),
            Ok(output) => {
                tracing::warn!(code = output.code, "subtitles could not be fetched");
                None
            }
            Err(error) => {
                tracing::warn!(%error, "subtitles could not be fetched");
                None
            }
        };
        Ok(match read {
            Some(found) => (Some(found), None),
            None => failed,
        })
    }

    /// Gives besides the end what yt-dlp has said. Ends early when the stream is not cut as `had`
    /// says. Otherwise the cut is written down as soon as it is known, for a kill may come any
    /// time.
    async fn watch_ytdlp(
        &self,
        run: &Run<'_>,
        program: Program,
        hls: bool,
        had: Option<Cut>,
    ) -> Result<(Watched, Heard), End> {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let (name, named) = oneshot::channel();
        let mut name = Some(name);
        let mut meter = Meter::new(run.expected);
        let (tell, shared) = (run.tell.clone(), heard.clone());
        let mut begun = false;
        let on_line = move |line: &str| {
            let mut heard = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if ytdlp::needs_ffmpeg(line) {
                heard.needs_ffmpeg = true;
                return Seen::Enough;
            }
            let reading = parse_ytdlp(line);
            if let Some(cut) = cut_of(line, reading.as_ref(), hls) {
                if *heard.cut.get_or_insert(cut) != cut {
                    // Only the first word counts: a live stream would grow.
                    return Seen::Nothing;
                }
                if had.is_some_and(|had| had != cut) {
                    return Seen::Enough;
                }
                if let Some(name) = name.take() {
                    // Listened to until the tool has ended.
                    let _ = name.send(cut);
                }
            }
            let Some(reading) = reading else {
                return Seen::Nothing;
            };
            // The first report tells what was there before.
            let step = meter.take(&reading);
            heard.moved |= step.moved && begun;
            begun = true;
            if let Some(progress) = step.report {
                tell(News::Progress(progress));
            }
            if step.moved {
                Seen::Progress
            } else {
                Seen::Nothing
            }
        };
        let write_down = async {
            if let Ok(cut) = named.await
                && let Err(error) = run.parts.put_cut(cut).await
            {
                // The parts are of no use to a later run then, and this one goes on.
                tracing::warn!(kind = ?error.kind(), "how a stream is cut could not be stored");
            }
        };
        let (watched, ()) =
            tokio::join!(self.watch(run, Tool::YtDlp, program, on_line), write_down);
        let heard = *heard.lock().unwrap_or_else(PoisonError::into_inner);
        Ok((watched?, heard))
    }

    async fn with_ffmpeg(&self, run: &Run<'_>, link: &StreamLink) -> Result<(), End> {
        // Before the page is told that it downloads: this is no matter of the network.
        let env = self.parts.env.for_ffmpeg(&self.proxy());
        let env = env.map_err(|_| DownloadError::ProxyUnsupported)?;
        self.begin(run, link, Tool::Ffmpeg).await?;
        let picky = link.hls && self.is_picky(run).await;
        let program = run.program(&run.ffmpeg, ffmpeg::args(link, picky), env);
        let tell = run.tell.clone();
        self.run_ffmpeg(run, program, move |progress| tell(News::Progress(progress)))
            .await
    }

    /// The video is there. What is left is to give it the container its name promises.
    async fn give_container(&self, run: &Run<'_>) -> Result<u64, End> {
        let video = run.parts.folder().join(VIDEO);
        let start = start_of(&video).await.map_err(|error| run.broken(&error))?;
        if ffmpeg::is_transport_stream(&start) {
            let env = self.parts.env.for_files();
            let program = run.program(&run.ffmpeg, ffmpeg::remux_args(), env);
            self.run_ffmpeg(run, program, |_| {}).await?;
        }
        let found = fs::metadata(&video).await;
        Ok(found.map_err(|error| run.broken(&error))?.len())
    }

    /// Runs an ffmpeg that writes the unfinished file, which becomes the video.
    async fn run_ffmpeg(
        &self,
        run: &Run<'_>,
        program: Program,
        report: impl Fn(Progress) + Send + 'static,
    ) -> Result<(), End> {
        self.write_with_ffmpeg(run, program, report).await?;
        run.finish_file().await
    }

    /// Runs an ffmpeg that writes the unfinished file. What it leaves when it fails is deleted.
    async fn write_with_ffmpeg(
        &self,
        run: &Run<'_>,
        program: Program,
        report: impl Fn(Progress) + Send + 'static,
    ) -> Result<(), End> {
        let mut blocks = FfmpegBlocks::default();
        let mut meter = Meter::new(run.expected);
        let on_line = move |line: &str| {
            let Some(reading) = blocks.take(line) else {
                return Seen::Nothing;
            };
            let step = meter.take(&reading);
            if let Some(progress) = step.report {
                report(progress);
            }
            if step.moved {
                Seen::Progress
            } else {
                Seen::Nothing
            }
        };
        let watched = match self.watch(run, Tool::Ffmpeg, program, on_line).await {
            Ok(watched) if watched.is_success() => return Ok(()),
            Ok(watched) => run.failure(Tool::Ffmpeg, &watched),
            Err(end) => end,
        };
        run.drop_unfinished().await;
        Err(watched)
    }

    async fn watch(
        &self,
        run: &Run<'_>,
        tool: Tool,
        program: Program,
        on_line: impl FnMut(&str) -> Seen + Send + 'static,
    ) -> Result<Watched, End> {
        let lock = run.parts.lock().map_err(|error| run.broken(&error))?;
        let watched = watch(&self.parts.processes, program, lock, run.stop, on_line).await;
        if let Err(ProcessError::Start { .. }) = &watched {
            // Another copy may do better the next time.
            self.parts.discovery.forget(discovered(tool)).await;
        }
        watched.map_err(|error| {
            if run.stop.is_cancelled() {
                return End::Stopped;
            }
            DownloadError::of_process(&error, tool, run.parts.folder()).into()
        })
    }

    async fn is_picky(&self, run: &Run<'_>) -> bool {
        let changed = fs::metadata(&run.ffmpeg).await;
        let key = (
            run.ffmpeg.clone(),
            changed.and_then(|found| found.modified()).ok(),
        );
        let known = |map: &HashMap<_, bool>| map.get(&key).copied();
        if let Some(picky) = known(&self.picky.lock().unwrap_or_else(PoisonError::into_inner)) {
            return picky;
        }
        let probe = Process {
            program: run.ffmpeg.clone(),
            args: ffmpeg::probe_args(),
            env: self.parts.env.for_files(),
            folder: run.parts.folder().to_owned(),
            timeout: PROBE_TIMEOUT,
            output_limit: PROBE_OUTPUT,
        };
        match self.parts.processes.run(probe, run.stop).await {
            Ok(output) => {
                let picky = String::from_utf8_lossy(&output.stdout).contains(ffmpeg::PICKY);
                let mut known = self.picky.lock().unwrap_or_else(PoisonError::into_inner);
                known.insert(key, picky);
                picky
            }
            Err(error) => {
                tracing::warn!(%error, "ffmpeg did not say what it can do");
                false
            }
        }
    }
}

fn discovered(tool: Tool) -> discovery::Tool {
    match tool {
        Tool::YtDlp => discovery::Tool::YtDlp,
        Tool::Ffmpeg => discovery::Tool::Ffmpeg,
    }
}

/// What yt-dlp has said in one run.
#[derive(Debug, Clone, Copy, Default)]
struct Heard {
    /// How the stream is cut.
    cut: Option<Cut>,
    /// Something was added to what was there.
    moved: bool,
    /// The stream is one for ffmpeg.
    needs_ffmpeg: bool,
}

/// What came of a run of yt-dlp that did not fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fetched {
    Whole,
    NeedsFfmpeg,
}

fn cut_of(line: &str, reading: Option<&Reading>, hls: bool) -> Option<Cut> {
    if hls {
        let total = fragments_named(line).or_else(|| reading?.fragments_total);
        total.map(Cut::Fragments)
    } else {
        reading?.total.map(Cut::Bytes)
    }
}

/// The first bytes of a file.
async fn start_of(path: &Path) -> io::Result<Vec<u8>> {
    let mut start = Vec::new();
    let file = fs::File::open(path).await?;
    file.take(512).read_to_end(&mut start).await?;
    Ok(start)
}
