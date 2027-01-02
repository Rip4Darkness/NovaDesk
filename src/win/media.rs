//! Whatever is playing, from any app that tells Windows about it: Spotify, browsers and most players.
use super::Pixels;
use crate::lyrics::{self, Line};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::{
    Foundation::{TimeSpan, Uri},
    Media::{Control::*, MediaPlaybackAutoRepeatMode as Repeat},
    Storage::Streams::DataReader,
    core::Result,
};

#[derive(Clone, Default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub at: Duration,
    pub length: Duration,
    /// What the player allows: next, previous, shuffle, repeat and moving to another part.
    pub can: [bool; 5],
    /// Spotify's own app plays it.
    pub spotify: bool,
}

pub enum Order { PlayPause, Next, Previous, Shuffle, Repeat, Seek(f32) }

pub struct Player {
    manager: GlobalSystemMediaTransportControlsSessionManager,
    /// The song whose artwork was already sent.
    shown: String,
}

impl Player {
    pub fn new() -> Result<Player> {
        Ok(Player { manager: GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?, shown: String::new() })
    }

    /// The song, and its artwork if that changed since last time: `Some(None)` means there is none.
    pub fn now(&mut self) -> Result<(Song, Option<Option<Pixels>>)> {
        let session = self.manager.GetCurrentSession()?;
        let info = session.TryGetMediaPropertiesAsync()?.join()?;
        let (state, line) = (session.GetPlaybackInfo()?, session.GetTimelineProperties()?);
        let span = |t: TimeSpan| Duration::from_nanos(t.Duration.max(0) as u64 * 100);
        let playing = state.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let (start, end) = (span(line.StartTime()?), span(line.EndTime()?));
        let length = end.saturating_sub(start);
        let mut at = span(line.Position()?).saturating_sub(start);
        if playing {
            // Apps report the position only now and then, so the time since is added. Windows counts from the year 1601.
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() + Duration::from_secs(11_644_473_600);
            let since = now.saturating_sub(Duration::from_nanos(line.LastUpdatedTime()?.UniversalTime.max(0) as u64 * 100));
            if since < Duration::from_secs(86_400) {
                at += since;
            }
        }
        let song = Song {
            title: info.Title()?.to_string(),
            artist: info.Artist()?.to_string(),
            playing,
            shuffle: state.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false),
            repeat: state.AutoRepeatMode().and_then(|v| v.Value()).is_ok_and(|m| m != Repeat::None),
            at: at.min(length),
            length,
            can: {
                let all = state.Controls()?;
                [all.IsNextEnabled()?, all.IsPreviousEnabled()?, all.IsShuffleEnabled()?, all.IsRepeatEnabled()?, all.IsPlaybackPositionEnabled()?]
            },
            spotify: session.SourceAppUserModelId().is_ok_and(|id| id.to_string().to_lowercase().contains("spotify")),
        };
        let id = format!("{}\n{}", song.title, song.artist);
        let art = (id != self.shown).then(|| cover(&info).ok());
        // Artwork often arrives a moment after the title, so a miss is tried again.
        if matches!(art, Some(Some(_))) {
            self.shown = id;
        }
        Ok((song, art))
    }

    pub fn order(&self, order: Order) -> Result<()> {
        let session = self.manager.GetCurrentSession()?;
        let state = session.GetPlaybackInfo()?;
        match order {
            Order::PlayPause => session.TryTogglePlayPauseAsync()?,
            Order::Next => session.TrySkipNextAsync()?,
            Order::Previous => session.TrySkipPreviousAsync()?,
            Order::Shuffle => session.TryChangeShuffleActiveAsync(!state.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false))?,
            Order::Repeat => {
                let on = state.AutoRepeatMode().and_then(|v| v.Value()).is_ok_and(|m| m != Repeat::None);
                session.TryChangeAutoRepeatModeAsync(if on { Repeat::None } else { Repeat::List })?
            }
            Order::Seek(part) => {
                let line = session.GetTimelineProperties()?;
                let (start, end) = (line.StartTime()?.Duration, line.EndTime()?.Duration);
                session.TryChangePlaybackPositionAsync(start + ((end - start) as f64 * part as f64) as i64)?
            }
        }.join()?;
        Ok(())
    }
}

/// Asks LRCLIB, a free and open lyrics library, for the song's timed words. It is only told the song and the artist.
pub fn words(title: &str, artist: &str, length: Duration) -> Option<Vec<Line>> {
    let (title, artist) = lyrics::tidy(title, artist);
    let ask = |address: String| -> Result<String> { Ok(crate::update::client()?.GetStringAsync(&Uri::CreateUri(&address.into())?)?.join()?.to_string()) };
    let safe = |t: &str| Uri::EscapeComponent(&t.into()).map(|t| t.to_string()).ok();
    let song = format!("track_name={}&artist_name={}", safe(&title)?, safe(&artist)?);
    ask(format!("https://lrclib.net/api/get?{song}&duration={}", length.as_secs())).ok().and_then(|a| lyrics::pick(&a, length))
        .or_else(|| lyrics::pick(&ask(format!("https://lrclib.net/api/search?{song}")).ok()?, length))
}

fn cover(info: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Pixels> {
    let stream = info.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    super::shell::picture(&bytes, 256).ok_or_else(windows::core::Error::empty)
}
