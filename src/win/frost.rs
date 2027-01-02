//! Frosted glass: blurs what is behind one of our see-through windows, only inside the shape drawn there. Windows' usual
//! blur fills whole windows with square corners, so this is a window of its own right behind ours, which Windows draws.
use windows::{
    System::DispatcherQueueController,
    UI::Composition::{Compositor, Desktop::DesktopWindowTarget, RectangleClip, SpriteVisual},
    Win32::{
        Foundation::*,
        Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute},
        System::{LibraryLoader::GetModuleHandleW, Registry::*, WinRT::{Composition::ICompositorDesktopInterop, CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions}},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, Interface, Result, w},
};
use windows_numerics::{Vector2, Vector3};

/// The shape in the window's pixels, how round it is at the top and at the bottom, and how much of it can be seen.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Shape {
    pub left: f32,
    pub top: f32,
    pub wide: f32,
    pub tall: f32,
    pub high: f32,
    pub low: f32,
    pub part: f32,
}

/// What draws on this thread. Kept for as long as any glass is there.
pub struct Painter {
    compositor: Compositor,
    /// The compositor sends what changed by way of this queue.
    _queue: DispatcherQueueController,
}

impl Painter {
    /// None on a Windows that is too old for it, or when the person turned see-through effects off.
    pub fn new() -> Option<Self> {
        unsafe {
            let (mut on, mut size) = (1u32, 4);
            let _ = RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut size));
            if on == 0 {
                return None;
            }
            let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
            let queue = CreateDispatcherQueueController(options).ok()?;
            Some(Self { compositor: Compositor::new().ok()?, _queue: queue })
        }
    }
}

pub struct Frost {
    window: HWND,
    sheet: SpriteVisual,
    clip: RectangleClip,
    shape: Shape,
    _target: DesktopWindowTarget,
}

impl Frost {
    pub fn new(painter: &Painter) -> Result<Self> {
        unsafe extern "system" fn plain(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(hwnd, message, w, l) }
        }
        unsafe {
            let (here, class) = (GetModuleHandleW(None)?.into(), w!("NovaDeskFrost"));
            // Only the first one counts.
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: here, lpszClassName: class, ..Default::default() });
            let look = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let window = CreateWindowExW(look, class, w!("Nova Desk glass"), WS_POPUP, 0, 0, 1, 1, None, None, Some(here), None)?;
            let all = || -> Result<Self> {
                SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
                let on = BOOL::from(true);
                DwmSetWindowAttribute(window, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, size_of::<BOOL>() as u32)?;
                let compositor = &painter.compositor;
                let target = compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)?;
                let (sheet, clip) = (compositor.CreateSpriteVisual()?, compositor.CreateRectangleClip()?);
                sheet.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
                sheet.SetClip(&clip)?;
                sheet.SetOpacity(0.0)?;
                target.SetRoot(&sheet)?;
                Ok(Self { window, sheet, clip, shape: Shape::default(), _target: target })
            };
            all().inspect_err(|_| {
                let _ = DestroyWindow(window);
            })
        }
    }

    /// Moves it right behind this window, as large as that one is.
    pub fn under(&self, above: HWND) {
        unsafe {
            let (mut want, mut now) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(above, &mut want);
            let _ = GetWindowRect(self.window, &mut now);
            if now != want || !IsWindowVisible(self.window).as_bool() || GetWindow(above, GW_HWNDNEXT).ok() != Some(self.window) {
                let _ = SetWindowPos(self.window, Some(above), want.left, want.top, want.right - want.left, want.bottom - want.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }

    pub fn hide(&self) {
        unsafe {
            if IsWindowVisible(self.window).as_bool() {
                let _ = ShowWindow(self.window, SW_HIDE);
            }
        }
    }

    pub fn draw(&mut self, s: Shape) {
        if s != self.shape {
            self.shape = s;
            let _ = self.paint(s);
        }
    }

    fn paint(&self, s: Shape) -> Result<()> {
        let round = |r: f32| Vector2 { X: r, Y: r };
        self.sheet.SetOffset(Vector3 { X: s.left, Y: s.top, Z: 0.0 })?;
        self.sheet.SetSize(Vector2 { X: s.wide, Y: s.tall })?;
        self.sheet.SetOpacity(s.part.clamp(0.0, 1.0))?;
        self.clip.SetRight(s.wide)?;
        self.clip.SetBottom(s.tall)?;
        self.clip.SetTopLeftRadius(round(s.high))?;
        self.clip.SetTopRightRadius(round(s.high))?;
        self.clip.SetBottomLeftRadius(round(s.low))?;
        self.clip.SetBottomRightRadius(round(s.low))
    }
}

impl Drop for Frost {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
