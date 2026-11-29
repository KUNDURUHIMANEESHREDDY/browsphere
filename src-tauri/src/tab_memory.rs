//! Low-impact WebView2 suspension for inactive tabs.
 //! Unlike discarding the renderer, suspension keeps the document and form state.
use std::time::{Duration, Instant};

pub const IDLE_BEFORE_SUSPEND: Duration = Duration::from_secs(120);

pub fn should_suspend(
    since: Option<Instant>,
    now: Instant,
    is_active: bool,
    agent_uses_tab: bool,
) -> bool {
    !is_active
        && !agent_uses_tab
        && since.is_some_and(|hidden| now.saturating_duration_since(hidden) >= IDLE_BEFORE_SUSPEND)
}

#[cfg(windows)]
pub fn suspend_hidden(webview: &tauri::Webview) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_3, ICoreWebView2_8};
    use webview2_com::TrySuspendCompletedHandler;
    use windows_core::Interface;

    webview.with_webview(|native| {
        let Ok(core) = (unsafe { native.controller().CoreWebView2() }) else { return; };
        // Never pause an audio-playing tab, such as music or a voice conversation.
        let Ok(audio) = core.cast::<ICoreWebView2_8>() else { return; };
        let mut playing = windows_core::BOOL::default();
        if unsafe { audio.IsDocumentPlayingAudio(&mut playing) }.is_err() || playing.as_bool() {
            return;
        }
        let Ok(core3) = core.cast::<ICoreWebView2_3>() else { return; };
        let handler = TrySuspendCompletedHandler::create(Box::new(|status, suspended| {
            if status.is_err() || !suspended {
                tracing::debug!("WebView2 did not suspend inactive tab");
            }
            Ok(())
        }));
        if let Err(err) = unsafe { core3.TrySuspend(&handler) } {
            tracing::debug!("WebView2 inactive-tab suspend unavailable: {err}");
        }
    }).map_err(|e| format!("Could not schedule inactive-tab suspension: {e}"))
}

#[cfg(windows)]
pub fn resume(webview: &tauri::Webview) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows_core::Interface;

    webview.with_webview(|native| {
        let Ok(core) = (unsafe { native.controller().CoreWebView2() }) else { return; };
        let Ok(core3) = core.cast::<ICoreWebView2_3>() else { return; };
        if let Err(err) = unsafe { core3.Resume() } {
            tracing::debug!("WebView2 tab resume unavailable: {err}");
        }
    }).map_err(|e| format!("Could not schedule tab resume: {e}"))
}

#[cfg(not(windows))]
pub fn suspend_hidden(_webview: &tauri::Webview) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub fn resume(_webview: &tauri::Webview) -> Result<(), String> { Ok(()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sleeps_only_inactive_non_agent_tabs_after_timeout() {
        let now = Instant::now();
        let old = now - IDLE_BEFORE_SUSPEND - Duration::from_secs(1);
        let recent = now - Duration::from_secs(10);
        assert!(should_suspend(Some(old), now, false, false));
        assert!(!should_suspend(Some(recent), now, false, false));
        assert!(!should_suspend(Some(old), now, true, false));
        assert!(!should_suspend(Some(old), now, false, true));
        assert!(!should_suspend(None, now, false, false));
    }
}
