//! GPU-only host backdrop below GPUI's swap chain. No screen capture or readback.
use std::cell::RefCell;
use windows::{
    core::*,
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::*,
    System::DispatcherQueueController,
    UI::Composition::{Compositor, CompositionEffectBrush, CompositionEffectSourceParameter, SpriteVisual, Desktop::DesktopWindowTarget},
    Win32::{
        Foundation::E_INVALIDARG,
        Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH},
        System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            Composition::ICompositorDesktopInterop, Graphics::Direct2D::*},
    },
};

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlur {
    source: IGraphicsEffectSource,
    name: RefCell<HSTRING>,
}
impl IGraphicsEffectSource_Impl for GaussianBlur_Impl {}
impl IGraphicsEffect_Impl for GaussianBlur_Impl {
    fn Name(&self) -> Result<HSTRING> { Ok(self.name.borrow().clone()) }
    fn SetName(&self, value: &HSTRING) -> Result<()> { *self.name.borrow_mut() = value.clone(); Ok(()) }
}
impl IGraphicsEffectD2D1Interop_Impl for GaussianBlur_Impl {
    fn GetEffectId(&self) -> Result<GUID> { Ok(GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5)) }
    fn GetNamedPropertyMapping(&self, name: &PCWSTR, index: *mut u32, mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        if unsafe { name.to_string()? } != "BlurAmount" { return Err(E_INVALIDARG.into()); }
        unsafe { *index = 0; *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT; }
        Ok(())
    }
    fn GetPropertyCount(&self) -> Result<u32> { Ok(3) }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(0.)?.cast(),
            1 => PropertyValue::CreateUInt32(1)?.cast(), // balanced optimization
            2 => PropertyValue::CreateUInt32(1)?.cast(), // hard edge; extend boundary pixels
            _ => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 { Ok(self.source.clone()) } else { Err(E_INVALIDARG.into()) }
    }
    fn GetSourceCount(&self) -> Result<u32> { Ok(1) }
}

thread_local! {
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

pub(super) struct HostBackdrop {
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    brush: CompositionEffectBrush,
}
impl HostBackdrop {
    pub fn new(hwnd: windows::Win32::Foundation::HWND) -> anyhow::Result<Self> {
        if windows::System::DispatcherQueue::GetForCurrentThread().is_err() {
            QUEUE.with(|slot| -> Result<()> {
                if slot.borrow().is_none() {
                    *slot.borrow_mut() = Some(unsafe { CreateDispatcherQueueController(DispatcherQueueOptions {
                        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                        threadType: DQTYPE_THREAD_CURRENT,
                        apartmentType: DQTAT_COM_NONE,
                    })? });
                }
                Ok(())
            })?;
        }
        let enabled = BOOL(1);
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH,
            &enabled as *const _ as _, std::mem::size_of::<BOOL>() as u32)?; }
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // GPUI's DirectComposition target uses topmost=true. This target stays below it.
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let source = CompositionEffectSourceParameter::Create(&HSTRING::from("Desktop"))?;
        let effect: IGraphicsEffect = GaussianBlur {
            source: source.cast()?, name: RefCell::new(HSTRING::from("Blur")),
        }.into();
        let properties: windows_collections::IIterable<HSTRING> = vec![HSTRING::from("Blur.BlurAmount")].into();
        let factory = compositor.CreateEffectFactoryWithProperties(&effect, &properties)?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&HSTRING::from("Desktop"), &compositor.CreateHostBackdropBrush()?)?;
        let visual = compositor.CreateSpriteVisual()?;
        visual.SetRelativeSizeAdjustment(windows_numerics::Vector2 { X: 1., Y: 1. })?;
        visual.SetBrush(&brush)?;
        target.SetRoot(&visual)?;
        Ok(Self { _compositor: compositor, _target: target, visual, brush })
    }
    pub fn set_radius(&self, radius: f32) -> anyhow::Result<()> {
        self.brush.Properties()?.InsertScalar(&HSTRING::from("Blur.BlurAmount"), radius.clamp(0., 64.))?;
        // Keep the blurred backdrop fully present. Fading it mixes sharp desktop
        // detail into the blur and changes transparency instead of blur radius.
        // Zero also hides the visual when returning to an opaque window style.
        self.visual.SetOpacity(if radius > 0. { 1. } else { 0. })?;
        Ok(())
    }
}
