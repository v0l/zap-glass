use crate::lumina::LuminaPlayer;
use crate::player_state::{Effect, Event};
use crate::sources::{Choice, Device, Source, plan};
use crate::stream_page::Watch;

pub struct Deck {
    pub watch: Watch,
    pub player: LuminaPlayer,
}

pub fn addresses(sources: &[Source], device: &Device) -> Result<Vec<String>, String> {
    let all = plan(sources, device);
    let refused = all.iter().find_map(|c| c.refused.clone());
    let urls: Vec<String> = all
        .into_iter()
        .filter_map(|Choice { url, refused }| refused.is_none().then_some(url))
        .collect();
    if urls.is_empty() {
        return Err(refused.unwrap_or_else(|| "this video has no playable address".to_string()));
    }
    Ok(urls)
}

pub fn fail(watch: &mut Watch, reason: String) {
    tracing::error!(reason, "nothing to play");
    watch.opened = true;
    watch.state.apply(Event::Open);
    watch.state.apply(Event::Failed(reason));
}

pub fn start(watch: &mut Watch, player: &mut LuminaPlayer) {
    let Some(url) = watch.urls.get(watch.source) else {
        return;
    };
    player.apply(vec![Effect::ApplyAudio {
        muted: watch.state.muted,
        volume: watch.state.volume,
    }]);
    player.open(url, None);
    watch.opened = true;
    let fx = watch.state.apply(Event::Open);
    player.apply(fx);
    if !watch.state.wants_play {
        player.set_paused(true);
    }
}

pub fn pump(watch: &mut Watch, player: &mut LuminaPlayer) {
    for e in player.tick() {
        if let Event::Failed(reason) = &e
            && watch.source + 1 < watch.urls.len()
        {
            tracing::warn!(reason, source = watch.source, "trying the next source");
            watch.source += 1;
            start(watch, player);
            return;
        }
        let fx = watch.state.apply(e);
        player.apply(fx);
    }
}

pub fn set_playing(watch: &mut Watch, player: Option<&mut LuminaPlayer>, on: bool) {
    let fx = watch
        .state
        .apply(if on { Event::Play } else { Event::Pause });
    if let Some(p) = player {
        p.apply(fx);
        p.set_paused(!on);
    }
}
