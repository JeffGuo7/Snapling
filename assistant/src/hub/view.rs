use super::{Ui, surface};
use serde_json::Value;
use tao::{event_loop::EventLoopProxy, window::Window};
pub(super) enum View {
    #[cfg(windows)]
    Native(Box<std::cell::RefCell<super::native::Panel>>),
    Web(Box<Browser>),
}
pub(super) struct Browser {
    surface: Option<surface::Surface>,
    profile: Option<tempfile::TempDir>,
}
impl Drop for Browser {
    fn drop(&mut self) {
        #[cfg(windows)]
        let handle = self
            .surface
            .as_ref()
            .and_then(|s| surface::browser_process(&s.view));
        self.surface.take();
        if let Some(p) = self.profile.take() {
            surface::cleanup(
                p,
                #[cfg(windows)]
                handle,
            )
        }
    }
}
impl View {
    pub fn new(
        window: &Window,
        proxy: &EventLoopProxy<Ui>,
        html: impl FnOnce() -> String,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        #[cfg(windows)]
        if !(cfg!(debug_assertions)
            && (std::env::var_os("SNAPLING_QA_WEB").is_some()
                || std::env::var_os("SNAPLING_QA_HUB").is_some()))
        {
            let panel = super::native::Panel::new(window, proxy)?;
            return Ok(Self::Native(Box::new(std::cell::RefCell::new(panel))));
        }
        let profile = tempfile::Builder::new().prefix("Snapling-Hub-").tempdir()?;
        let surface = surface::build_surface(window, profile.path(), proxy, &html(), 0)?;
        Ok(Self::Web(Box::new(Browser {
            surface: Some(surface),
            profile: Some(profile),
        })))
    }
    pub fn focus(&self) {
        match self {
            #[cfg(windows)]
            Self::Native(p) => p.borrow().focus(),
            Self::Web(b) => {
                let _ = b.surface.as_ref().unwrap().view.focus();
            }
        }
    }
    #[cfg(windows)]
    pub fn active(&self, focused: bool) {
        if let Self::Web(b) = self {
            use wry::{MemoryUsageLevel, WebViewExtWindows};
            let _ = b
                .surface
                .as_ref()
                .unwrap()
                .view
                .set_memory_usage_level(if focused {
                    MemoryUsageLevel::Normal
                } else {
                    MemoryUsageLevel::Low
                });
        }
    }
    #[cfg(windows)]
    pub fn control(&self, id: u32) {
        if let Self::Native(panel) = self {
            panel.borrow_mut().control(id)
        }
    }
    #[cfg(windows)]
    pub fn layout(&self) {
        if let Self::Native(panel) = self {
            panel.borrow_mut().layout()
        }
    }
}
pub(super) fn emit(view: &View, v: Value) {
    match view {
        #[cfg(windows)]
        View::Native(p) => p.borrow_mut().receive(v),
        View::Web(b) => surface::emit(&b.surface.as_ref().unwrap().view, v),
    }
}
