// SPDX-License-Identifier: GPL-3.0-or-later

//! Stands in for yt-dlp, ffmpeg, ffprobe and curl in tests/worker_test.rs, by the name it is
//! started with (docs/15-testing.md, Downloads). It leaves the files that the real ones leave. The last part
//! of an address says what becomes of the download, since a tool gets no variables from a test.
//! Every start is written down in `$HOME/calls.log`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::thread::park;

const PACKET: usize = 188;
/// So that ten fragments are as large as the smallest episode that is believed.
const PACKETS: usize = 600;
const FRAGMENTS: usize = 10;

fn main() -> io::Result<()> {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_default();
    let args: Vec<_> = args.collect();
    match args.first().map(String::as_str) {
        Some("--version") => return say("2026.12.12"),
        Some("-version") => return say("ffmpeg version n9.1 Copyright (c) the FFmpeg developers"),
        Some("hold") => hold(),
        _ if args.iter().any(|arg| arg == "demuxer=hls") => {
            return say("  -extension_picky   <boolean>    .D.........");
        }
        _ => {}
    }
    let name = Path::new(&program).file_name().unwrap_or_default();
    let name = name.to_string_lossy();
    write_down(&name, &args)?;
    match name.as_ref() {
        "ffmpeg" => ffmpeg(&args),
        "ffprobe" => ffprobe(&args),
        "curl" => curl(&args),
        _ => ytdlp(&args),
    }
}

/// A whole episode of 24 minutes, unless the test has written down in `$HOME/probe.json` what to
/// say.
fn ffprobe(args: &[String]) -> io::Result<()> {
    let home = home();
    if args.iter().any(|arg| arg == "packet=pts_time") {
        return say(if fs::exists(Path::new(&home).join("cut-off"))? {
            "{}"
        } else {
            r#"{"packets":[{"pts_time":"1300.0"}]}"#
        });
    }
    if let Ok(report) = fs::read_to_string(Path::new(&home).join("probe.json")) {
        return say(&report);
    }
    say(
        r#"{"streams":[{"codec_type":"video"},{"codec_type":"audio"}],
            "format":{"format_name":"mov,mp4,m4a","duration":"1440.0"}}"#,
    )
}

fn curl(args: &[String]) -> io::Result<()> {
    let address = args.last().map(String::as_str).unwrap_or_default();
    match address.rsplit('/').next().unwrap_or_default() {
        "gone" => exit(22),
        "page" => say("<!DOCTYPE html><html></html>"),
        _ => say("WEBVTT\n\n00:01.000 --> 00:02.000\nHello"),
    }
}

fn say(line: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")?;
    out.flush()
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn write_down(name: &str, args: &[String]) -> io::Result<()> {
    let mut variables: Vec<_> = std::env::vars().map(|(name, _)| name).collect();
    variables.sort();
    let path = Path::new(&home()).join("calls.log");
    let mut log = OpenOptions::new().create(true).append(true).open(path)?;
    let line = format!("{name}\t{}\t{}\n", args.join(" "), variables.join(" "));
    log.write_all(line.as_bytes())
}

/// Lets the test know that it has come so far, and goes no further.
fn wait_here() -> io::Result<()> {
    fs::write(Path::new(&home()).join("waits"), "")?;
    hold()
}

/// Until it is killed.
fn hold() -> ! {
    loop {
        park();
    }
}

fn after<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter().skip_while(|arg| *arg != name).nth(1)
}

/// A piece of a transport stream, another one for each number.
fn fragment(number: usize) -> Vec<u8> {
    let mut packet = [number as u8; PACKET];
    packet[0] = 0x47;
    packet.repeat(PACKETS)
}

fn ytdlp(args: &[String]) -> io::Result<()> {
    let (Some(address), Some(name)) = (after(args, "--"), after(args, "-o")) else {
        exit(2);
    };
    let scenario = address.rsplit('/').next().unwrap_or_default();
    let (part, state) = (format!("{name}.part"), format!("{name}.ytdl"));
    let total = match scenario {
        "recut" => 12,
        // Fewer than `half` leaves behind.
        "shorter" | "shorter-unnamed" => 3,
        _ => FRAGMENTS,
    };

    match scenario {
        "silent" => hold(),
        "delegated" => {
            eprintln!(
                "WARNING: [hlsnative] Unsupported features have been detected; \
                 extraction will be delegated to ffmpeg"
            );
            eprintln!("ERROR: m3u8 download detected but ffmpeg could not be found");
            exit(1);
        }
        "encrypted" => {
            eprintln!(
                "WARNING: [hlsnative] The stream has AES-128 encryption and neither ffmpeg nor \
                 pycryptodomex are available; decryption will be performed natively, but will be \
                 extremely slow"
            );
            hold();
        }
        "two-formats" => {
            eprintln!(
                "WARNING: You have requested merging of multiple formats but ffmpeg is not \
                 installed. The formats won't be merged"
            );
            // Two files would come, and none with the name of the video.
            return Ok(());
        }
        "no-data" => {
            eprintln!("ERROR: Did not get any data blocks");
            exit(1);
        }
        "noisy" => {
            let mut out = io::stdout().lock();
            out.write_all(b"\xff\xfe\x00 not text \x80\n")?;
            out.write_all(&vec![b'x'; 100_000])?;
            out.write_all(b"\nMRDL|\nMRDL|downloading|-5|NaN|inf|1e400|12:30|,|0\n")?;
            say(&format!("[hls] Total fragments: 10 of {address}"))?;
        }
        _ => {}
    }

    if scenario != "shorter-unnamed" {
        say(&format!("[hlsnative] Total fragments: {total}"))?;
    }
    // As far as the state says, whatever the file holds.
    let done: usize = fs::read_to_string(&state)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or_default();
    let mut file = OpenOptions::new().create(true).append(true).open(&part)?;
    for number in done..total {
        report(number, total)?;
        if number == 5 {
            stop_here(scenario, address)?;
        }
        file.write_all(&fragment(number))?;
        fs::write(&state, (number + 1).to_string())?;
    }
    if done < total {
        report(total, total)?;
    } else {
        say("MRDL|finished|NA|NA|NA|NA|NA|NA|NA")?;
    }
    drop(file);
    fs::rename(&part, name)?;
    fs::remove_file(&state)
}

fn stop_here(scenario: &str, address: &str) -> io::Result<()> {
    match scenario {
        "half" => {
            // The packaged yt-dlp is two processes as well.
            Command::new(std::env::current_exe()?)
                .arg("hold")
                .stdin(Stdio::inherit())
                .spawn()?;
            wait_here()
        }
        "forbidden" => {
            eprintln!("ERROR: unable to download {address}: HTTP Error 403: Forbidden");
            exit(1);
        }
        "full" => {
            eprintln!("ERROR: [Errno 28] No space left on device");
            exit(1);
        }
        _ => Ok(()),
    }
}

fn report(done: usize, total: usize) -> io::Result<()> {
    let size = PACKET * PACKETS;
    let (received, estimate) = (done * size, total * size);
    say(&format!(
        "MRDL|downloading|{received}|NA|{estimate}.0|250000.5|NA|{done}|{total}"
    ))
}

fn ffmpeg(args: &[String]) -> io::Result<()> {
    let (Some(source), Some(target)) = (after(args, "-i"), args.last()) else {
        exit(2);
    };
    let mut out = File::create(target)?;
    if args.iter().any(|arg| arg == "mov_text") {
        if fs::exists(Path::new(&home()).join("no-embedding"))? {
            exit(1);
        }
        out.write_all(&fs::read(source)?)?;
        return out.write_all(b"SUBS");
    }
    out.write_all(b"MP4")?;
    if let Some(name) = source.strip_prefix("file:") {
        if fs::exists(Path::new(&home()).join("hold-remux"))? {
            wait_here()?;
        }
        out.write_all(&fs::read(name)?)?;
        return say("progress=end");
    }
    say("total_size=3\nout_time_us=1000000\nspeed=2.0x\nprogress=continue")?;
    match source.rsplit('/').next().unwrap_or_default() {
        "half" => wait_here()?,
        "skips" => {
            // All that ffmpeg 5 says. Later ones add that it is skipped.
            eprintln!("[hls @ 0x1] Failed to open segment 3 of playlist 0");
            // It would go on, and end with 0.
            hold();
        }
        "forbidden" => {
            eprintln!("[https @ 0x1] HTTP error 403 Forbidden\nError opening input file {source}.");
            exit(8);
        }
        "full" => exit(228),
        _ => {}
    }
    let inputs = args.iter().filter(|arg| *arg == "-i").count();
    write!(out, " of {inputs}")?;
    say("total_size=8\nout_time_us=2000000\nprogress=end")
}
