// SPDX-License-Identifier: GPL-3.0-or-later

//! Studios, the people who make the shows, and the characters in them, each with a page of
//! their shows.

use moonreel_common::ids::AnilistId;
use moonreel_storage::ShowData;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::client::AnilistClient;
use super::discover::PageInfo;
use super::model::{CharacterEdges, Media, PersonNode, VoiceActorNode, description};
use super::queries;
use crate::CatalogError;
use moonreel_common::limiter::Priority;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum WorksSort {
    #[default]
    Popularity,
    Newest,
}

impl WorksSort {
    fn order(self) -> &'static str {
        match self {
            Self::Popularity => "POPULARITY_DESC",
            Self::Newest => "START_DATE_DESC",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StudioInfo {
    pub id: u32,
    pub name: String,
    /// Not so for a company that only pays for shows or sells them.
    pub animation: bool,
    pub has_next_page: bool,
}

/// A studio where it is named beside something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StudioRef {
    pub id: u32,
    pub name: String,
}

/// What a search of everything finds.
#[derive(Debug)]
pub struct Found {
    pub shows: Vec<ShowData>,
    pub studios: Vec<StudioRef>,
    pub people: Vec<PersonRef>,
}

/// A person or a character on a page of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Person {
    pub id: u32,
    pub name: String,
    pub native_name: Option<String>,
    pub image_url: Option<String>,
    /// Plain text, without what AniList marks as a spoiler.
    pub description: Option<String>,
}

/// A person or a character where they are named beside something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PersonRef {
    pub id: u32,
    pub name: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StaffInfo {
    pub person: Person,
    pub occupations: Vec<String>,
    pub voiced: Vec<VoiceRole>,
    pub worked: Vec<StaffWork>,
    /// Whether there is more of either.
    pub has_next_page: bool,
}

/// A character someone is the voice of in a show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VoiceRole {
    pub anilist_id: AnilistId,
    /// AniList's word: `MAIN`, `SUPPORTING` or `BACKGROUND`.
    pub role: Option<String>,
    pub character: PersonRef,
}

/// What else someone did for a show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StaffWork {
    pub anilist_id: AnilistId,
    /// In AniList's words, such as `Director`.
    pub role: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterInfo {
    pub character: Person,
    pub roles: Vec<CharacterRole>,
    pub has_next_page: bool,
}

/// A show a character is in, and who voices it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterRole {
    pub anilist_id: AnilistId,
    /// AniList's word: `MAIN`, `SUPPORTING` or `BACKGROUND`.
    pub role: Option<String>,
    pub voices: Vec<Voice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Voice {
    pub person: PersonRef,
    /// AniList's name of it, such as `Japanese`.
    pub language: Option<String>,
}

/// A character of a show with its voices in every language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VoicedCharacter {
    pub character: PersonRef,
    pub role: Option<String>,
    pub voices: Vec<Voice>,
}

/// A page of a studio's shows as AniList answers it.
pub(super) struct StudioMedia {
    id: u32,
    name: String,
    animation: bool,
    pub(super) page_info: PageInfo,
    pub(super) media: Vec<Media>,
}

#[derive(Deserialize)]
struct RawPerson {
    id: u32,
    name: Option<RawName>,
    image: Option<RawImage>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct RawName {
    full: Option<String>,
    native: Option<String>,
}

#[derive(Deserialize)]
struct RawImage {
    large: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Works<T> {
    page_info: Option<PageInfo>,
    edges: Vec<T>,
}

impl<T> Works<T> {
    fn goes_on(&self) -> bool {
        let info = self.page_info.as_ref();
        info.and_then(|info| info.has_next_page) == Some(true)
    }
}

impl RawPerson {
    fn person(self) -> Person {
        let (full, native) = self
            .name
            .map_or((None, None), |name| (name.full, name.native));
        Person {
            id: self.id,
            name: full.or_else(|| native.clone()).unwrap_or_default(),
            native_name: native,
            image_url: self.image.and_then(|image| image.large),
            description: self.description.as_deref().and_then(description),
        }
    }
}

fn person_ref(node: PersonNode) -> Option<PersonRef> {
    let (id, name, image_url) = node.named()?;
    Some(PersonRef {
        id,
        name,
        image_url,
    })
}

fn voices(actors: Vec<VoiceActorNode>) -> Vec<Voice> {
    let voices = actors.into_iter().filter_map(|actor| {
        Some(Voice {
            person: person_ref(actor.person)?,
            language: actor.language_v2,
        })
    });
    voices.collect()
}

/// The show of an edge, once in `shows`. None for a book or an adult entry.
fn work(node: Option<Media>, shows: &mut Vec<ShowData>) -> Option<AnilistId> {
    let show = node.filter(Media::is_anime)?.into_listed()?;
    let id = show.anilist_id;
    if !shows.iter().any(|kept| kept.anilist_id == id) {
        shows.push(show);
    }
    Some(id)
}

impl AnilistClient {
    /// Up to `count` shows, studios and people under the same words, in one request.
    pub async fn search(
        &self,
        text: &str,
        count: usize,
        priority: Priority,
    ) -> Result<Found, CatalogError> {
        #[derive(Deserialize)]
        struct Shows {
            media: Vec<Media>,
        }
        #[derive(Deserialize)]
        struct Studios {
            studios: Vec<StudioRef>,
        }
        #[derive(Deserialize)]
        struct People {
            staff: Vec<PersonNode>,
        }
        #[derive(Deserialize)]
        struct Data {
            shows: Shows,
            studios: Studios,
            people: People,
        }
        let data: Data = self
            .ask(&queries::search(count), json!({ "text": text }), priority)
            .await?;
        let shows = data.shows.media.into_iter();
        let people = data.people.staff.into_iter();
        Ok(Found {
            shows: shows.filter_map(Media::into_listed).collect(),
            studios: data.studios.studios,
            people: people.filter_map(person_ref).collect(),
        })
    }

    pub(super) async fn studio_media(
        &self,
        id: u32,
        page: u32,
        order: &str,
        filtered: bool,
        priority: Priority,
    ) -> Result<StudioMedia, CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct StudioWorks {
            page_info: Option<PageInfo>,
            nodes: Vec<Media>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Studio {
            id: u32,
            name: String,
            is_animation_studio: bool,
            media: Option<StudioWorks>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Studio")]
            studio: Option<Studio>,
        }
        let variables = json!({ "id": id, "page": page, "sort": [order] });
        let data: Data = self
            .ask(&queries::studio(filtered), variables, priority)
            .await?;
        let studio = data.studio.ok_or(CatalogError::NotFound)?;
        let (page_info, media) = studio
            .media
            .map_or_else(Default::default, |media| (media.page_info, media.nodes));
        Ok(StudioMedia {
            id: studio.id,
            name: studio.name,
            animation: studio.is_animation_studio,
            page_info: page_info.unwrap_or_default(),
            media: media.into_iter().filter(Media::is_anime).collect(),
        })
    }

    /// A studio with one page of its shows.
    pub async fn studio(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
        priority: Priority,
    ) -> Result<(StudioInfo, Vec<ShowData>), CatalogError> {
        let found = self
            .studio_media(id, page, sort.order(), false, priority)
            .await?;
        let about = StudioInfo {
            id: found.id,
            name: found.name,
            animation: found.animation,
            has_next_page: found.page_info.has_next_page == Some(true),
        };
        let shows = found.media.into_iter().filter_map(Media::into_listed);
        Ok((about, shows.collect()))
    }

    /// Someone who works on shows, with one page of what they voiced and one of what else they
    /// did.
    pub async fn staff(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
        priority: Priority,
    ) -> Result<(StaffInfo, Vec<ShowData>), CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Voiced {
            character_role: Option<String>,
            characters: Option<Vec<Option<PersonNode>>>,
            node: Option<Media>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Worked {
            staff_role: Option<String>,
            node: Option<Media>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Staff {
            #[serde(flatten)]
            person: RawPerson,
            primary_occupations: Option<Vec<String>>,
            character_media: Option<Works<Voiced>>,
            staff_media: Option<Works<Worked>>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Staff")]
            staff: Option<Staff>,
        }
        let variables = json!({ "id": id, "page": page, "sort": [sort.order()] });
        let data: Data = self.ask(&queries::staff(), variables, priority).await?;
        let staff = data.staff.ok_or(CatalogError::NotFound)?;
        let has_next_page = staff.character_media.as_ref().is_some_and(Works::goes_on)
            || staff.staff_media.as_ref().is_some_and(Works::goes_on);
        let mut shows = Vec::new();
        let mut voiced = Vec::new();
        for edge in staff.character_media.into_iter().flat_map(|of| of.edges) {
            let Some(anilist_id) = work(edge.node, &mut shows) else {
                continue;
            };
            let characters = edge.characters.into_iter().flatten().flatten();
            voiced.extend(
                characters
                    .filter_map(person_ref)
                    .map(|character| VoiceRole {
                        anilist_id,
                        role: edge.character_role.clone(),
                        character,
                    }),
            );
        }
        let mut worked = Vec::new();
        for edge in staff.staff_media.into_iter().flat_map(|of| of.edges) {
            if let Some(anilist_id) = work(edge.node, &mut shows) {
                worked.push(StaffWork {
                    anilist_id,
                    role: edge.staff_role,
                });
            }
        }
        let about = StaffInfo {
            person: staff.person.person(),
            occupations: staff.primary_occupations.unwrap_or_default(),
            voiced,
            worked,
            has_next_page,
        };
        Ok((about, shows))
    }

    /// A character with one page of the shows it is in.
    pub async fn character(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
        priority: Priority,
    ) -> Result<(CharacterInfo, Vec<ShowData>), CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Role {
            character_role: Option<String>,
            #[serde(default)]
            voice_actors: Vec<VoiceActorNode>,
            node: Option<Media>,
        }
        #[derive(Deserialize)]
        struct Character {
            #[serde(flatten)]
            person: RawPerson,
            media: Option<Works<Role>>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Character")]
            character: Option<Character>,
        }
        let variables = json!({ "id": id, "page": page, "sort": [sort.order()] });
        let data: Data = self.ask(&queries::character(), variables, priority).await?;
        let found = data.character.ok_or(CatalogError::NotFound)?;
        let has_next_page = found.media.as_ref().is_some_and(Works::goes_on);
        let mut shows = Vec::new();
        let mut roles = Vec::new();
        for edge in found.media.into_iter().flat_map(|of| of.edges) {
            if let Some(anilist_id) = work(edge.node, &mut shows) {
                roles.push(CharacterRole {
                    anilist_id,
                    role: edge.character_role,
                    voices: voices(edge.voice_actors),
                });
            }
        }
        let about = CharacterInfo {
            character: found.person.person(),
            roles,
            has_next_page,
        };
        Ok((about, shows))
    }

    /// The characters of a show's page, each with its voices in every language. None of an
    /// adult entry.
    pub async fn cast(
        &self,
        id: AnilistId,
        priority: Priority,
    ) -> Result<Vec<VoicedCharacter>, CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Show {
            is_adult: bool,
            characters: Option<CharacterEdges>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Media")]
            media: Option<Show>,
        }
        let data: Data = self
            .ask(queries::CAST, json!({ "id": id }), priority)
            .await?;
        let show = data.media.ok_or(CatalogError::NotFound)?;
        if show.is_adult {
            return Ok(Vec::new());
        }
        let edges = show.characters.map(|of| of.edges).unwrap_or_default();
        let characters = edges.into_iter().filter_map(|edge| {
            Some(VoicedCharacter {
                character: person_ref(edge.node?)?,
                role: edge.role,
                voices: voices(edge.voice_actors),
            })
        });
        Ok(characters.collect())
    }
}
