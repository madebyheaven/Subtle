use super::engine;
use super::{
    set_startup, startup, PostMessageW, SendMessageW, Style, Win, COPYDATASTRUCT, QUIT, STYLE_DATA,
    WM_COPYDATA,
};
use cpui::{
    App, Appearance, Bitmap, Color, ColorStop, Font, FontSpec, GradientShape, Options, Rect,
    Sizing, Ui,
};

struct Settings {
    removal: Option<super::removal::Review>,
    owner: Win,
    style: Style,
    launch: bool,
}

pub fn show(owner: Win, style: Style, launch: bool) -> Result<(), cpui::Error> {
    let height = unsafe {
        use windows_sys::Win32::UI::{
            HiDpi::GetDpiForSystem,
            WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA},
        };
        let mut work: windows_sys::Win32::Foundation::RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::addr_of_mut!(work).cast(), 0);
        crate::settings_height(work.bottom - work.top, GetDpiForSystem())
    };
    let options = Options::new("Subtle settings")
        .appearance(Appearance::System)
        .size(470, height)
        .centered()
        .resizable(false)
        .font(FontSpec::Bytes(include_bytes!(
            "../../cpui-dev/assets/fonts/Inter-Regular.ttf"
        )))
        .font(FontSpec::Bytes(include_bytes!(
            "../../cpui-dev/assets/fonts/Inter-SemiBold.ttf"
        )))
        .icon(Bitmap::from_png(include_bytes!("../../icon.png")).unwrap());
    cpui::run(
        options,
        Settings {
            removal: None,
            owner,
            style,
            launch,
        },
    )
}
fn picker(ui: &mut Ui<'_>, s: &mut Style, index: usize, label: &str) {
    let mut color = Color::hex(s.rgb[index]);
    if ui
        .color_picker(&mut color)
        .aria_label(label)
        .disabled((index == 0 && s.clear()) || (index == 2 && s.popup_clear))
        .changed()
    {
        let channel = |v: f32| (v * 255.).round() as u32;
        s.rgb[index] = (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b);
        s.on[index] = true;
    }
}
fn slider(ui: &mut Ui<'_>, label: &str, value: &mut u8, px: bool, disabled: bool) {
    ui.row().w_fill().gap(12).children(|ui| {
        ui.text(label).muted().w(105);
        let range = if px { 1..=8 } else { 0..=100 };
        ui.slider(value, range)
            .aria_label(label)
            .disabled(disabled)
            .w(216);
        ui.spacer();
        ui.text(format!("{}{}", value, if px { " px" } else { "%" }));
    });
}
fn highlight(ui: &mut Ui<'_>, label: &str, opacity: &mut u8, rgb: &mut u32) {
    ui.row().w_fill().gap(8).children(|ui| {
        ui.text("Hover tint").muted().w(87);
        ui.slider(opacity, 0..=100)
            .aria_label(format!("{label} opacity"))
            .w(124);
        ui.text(if *opacity == 0 {
            "Default".to_string()
        } else {
            format!("{}%", opacity)
        });
        ui.spacer();
        let mut color = Color::hex(*rgb);
        if ui.color_picker(&mut color).aria_label(label).changed() {
            let channel = |v: f32| (v * 255.).round() as u32;
            *rgb = channel(color.r) << 16 | channel(color.g) << 8 | channel(color.b);
            if *opacity == 0 {
                *opacity = 15;
            }
        }
    });
}
fn preview(ui: &mut Ui<'_>, s: Style) {
    ui.canvas(Sizing::FILL, 134).paint(move |p| {
        let (w, h) = p.size();
        let c = Color::hex;
        let bar = c(s.rgb[0]);
        let dark_bar = s.clear()
            || (bar.r * 0.3 + bar.g * 0.6 + bar.b * 0.1) * s.task_opacity as f32
                + 23.0 * (1.0 - s.task_opacity as f32 / 100.)
                < 55.;
        let stops = [
            ColorStop::new(c(0x172b52), 0.),
            ColorStop::new(c(0x537a91), 0.53),
            ColorStop::new(c(0xecaa91), 1.),
        ];
        p.fill_gradient(
            Rect::new(0., 0., w, h),
            12.,
            GradientShape::Linear(115.),
            &stops,
        );
        p.rounded(Rect::new(w - 210., 14., 23., 23.), 11.5, c(0xffedcc));
        for (left, mid, right, shade) in [(37., 51., 32., 0x425b78), (65., 48., 61., 0x223b53)] {
            let mut hills = cpui::Path::new();
            hills
                .move_to(0., left)
                .quad_to(w * 0.18, left - 26., w * 0.44, mid)
                .quad_to(w * 0.62, mid + 20., w * 0.80, right + 12.)
                .quad_to(w * 0.91, right - 5., w, right)
                .line_to(w, h - 12.)
                .quad_to(w, h, w - 12., h)
                .line_to(12., h)
                .quad_to(0., h, 0., h - 12.)
                .close();
            p.fill_path(&hills, cpui::FillRule::NonZero, c(shade));
        }
        if !s.clear() {
            p.rounded(
                Rect::new(0., h - 40., w, 40.),
                [0., 0., 12., 12.],
                c(s.rgb[0]).alpha(s.task_opacity as f32 / 100.),
            );
        }
        for i in 0..4 {
            p.rect(
                Rect::new(
                    102. + (i % 2) as f32 * 10.,
                    h - 29. + (i / 2) as f32 * 10.,
                    8.5,
                    8.5,
                ),
                c(0x61ceff),
            );
        }
        for (i, color) in [0xffca66, 0x748fee, 0xbba5ff, 0x84ebc9, 0xff9577]
            .iter()
            .enumerate()
        {
            let x = 136. + i as f32 * 33.;
            if i == 1 {
                p.rounded(
                    Rect::new(x - 6., h - 35., 30., 30.),
                    6.,
                    if s.task_hover == 0 {
                        c(if dark_bar { 0xffffff } else { 0 }).alpha(0.06)
                    } else {
                        c(s.hover_rgb[0]).alpha(s.task_hover as f32 / 100.)
                    },
                );
            }
            p.rounded(Rect::new(x, h - 29., 18., 18.), 5., c(*color));
        }
        let l = w - 101.;
        // The sample flyout floats above the chevron. The status row stays separate.
        let x = w - 154.;
        let y = h - 123.;
        if !s.popup_clear {
            let bg = if s.popup_fill() {
                c(s.rgb[2]).alpha(s.fill_opacity as f32 / 100.)
            } else if p.theme().is_dark() {
                c(0x282a30)
            } else {
                c(0xf4f4f7)
            };
            p.rounded(Rect::new(x, y, 142., 72.), 9., bg);
        }
        if s.on[1] {
            let line = s.border_px as f32;
            let inset = line / 2.;
            let mut outline = cpui::Path::new();
            outline
                .move_to(x + 9., y + inset)
                .line_to(x + 133., y + inset)
                .quad_to(x + 142. - inset, y + inset, x + 142. - inset, y + 9.)
                .line_to(x + 142. - inset, y + 63.)
                .quad_to(x + 142. - inset, y + 72. - inset, x + 133., y + 72. - inset)
                .line_to(x + 9., y + 72. - inset)
                .quad_to(x + inset, y + 72. - inset, x + inset, y + 63.)
                .line_to(x + inset, y + 9.)
                .quad_to(x + inset, y + inset, x + 9., y + inset)
                .close();
            p.stroke_path(&outline, cpui::StrokeStyle::new(line), c(s.rgb[1]));
        }
        for (i, color) in [
            0x68d7ff, 0x73e499, 0xf7f5e9, 0xac89ed, 0x88cb69, 0xf29176, 0x6399ed,
        ]
        .iter()
        .enumerate()
        {
            let a = x + 12. + (i % 5) as f32 * 26.;
            let b = y + 15. + (i / 5) as f32 * 27.;
            if i == 2 {
                p.rounded(
                    Rect::new(a - 5., b - 5., 24., 24.),
                    5.,
                    if s.popup_hover == 0 {
                        c(if p.theme().is_dark() { 0xffffff } else { 0 }).alpha(0.06)
                    } else {
                        c(s.hover_rgb[1]).alpha(s.popup_hover as f32 / 100.)
                    },
                );
            }
            p.rounded(
                Rect::new(a, b, 14., 14.),
                if i % 2 == 0 { 7. } else { 3. },
                c(*color),
            );
            p.line((a + 4., b + 9.), (a + 10., b + 5.), 2., c(0x273647));
        }
        let ink = if dark_bar { c(0xffffff) } else { c(0x0a0b0d) };
        p.line((l + 10., h - 18.), (l + 14., h - 22.), 1.5, ink);
        p.line((l + 14., h - 22.), (l + 18., h - 18.), 1.5, ink);
        for i in 0..3 {
            p.rect(
                Rect::new(
                    l + 26. + 4. * i as f32,
                    h - 19. - 3. * i as f32,
                    2.,
                    4. + 3. * i as f32,
                ),
                ink,
            );
        }
        p.text(Font::ui(12.).bold(), (l + 46., h - 28.), "8:50", ink);
    });
}
impl App for Settings {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if let Some(review) = self.removal.as_mut() {
            if review.ui(ui, self.owner) {
                self.removal = None;
                ui.request_repaint();
            }
            return;
        }
        let status = unsafe { SendMessageW(self.owner, engine::STATUS, 0, 0) };
        ui.request_repaint_after(std::time::Duration::from_millis(
            if status == engine::WAITING { 300 } else { 1200 },
        ));
        let prev = self.style;
        let s = &mut self.style;
        ui.column().fill().p(20).gap(11).children(|ui| {
            ui.title("Subtle");
            let compact = ui.window_size().1 < 687.;
            let mut controls = |ui: &mut Ui<'_>| {
                if status==0{
                    preview(ui, *s);
                }else{
                    ui.card().w_fill().h(134).gap(6).children(|ui|{
                        if status==engine::WAITING {
                            ui.heading("Connecting to the taskbar");
                            ui.text("Waiting for Windows Explorer to respond. Your saved style will apply when connected.").muted().w_fill();
                        }else{
                            ui.heading("Taskbar background paused");
                            ui.text(match status{
                                engine::BUSY=>"Close the other TranslucentTB instance, then retry.",
                                engine::MISSING=>"Check that the full engine folder is present and writable.",
                                engine::TIMEOUT=>"Explorer did not respond. Restart Windows Explorer in Task Manager, then retry.",
                                _=>"The helper stopped. Retry, or restart Windows Explorer in Task Manager first if you saw a XAML error.",
                            }).muted().w_fill();
                            if ui.button("Retry").primary().w(90).clicked(){
                                unsafe{PostMessageW(self.owner,engine::RETRY,0,0);}
                                ui.request_repaint();
                            }
                        }
                    });
                }
                ui.card().w_fill().gap(4).children(|ui| {
                    ui.row().w_fill().children(|ui| {
                        ui.heading("Taskbar");
                        ui.spacer();
                        let mut clear = s.clear();
                        ui.switch(&mut clear, "Clear");
                        s.set_clear(clear);
                    });
                    ui.row().w_fill().children(|ui| {
                        ui.text(if s.clear() {
                            "No background"
                        } else {
                            "Background color"
                        })
                        .muted();
                        ui.spacer();
                        picker(ui, s, 0, "Taskbar color");
                    });
                    let clear = s.clear();
                    slider(ui, "Opacity", &mut s.task_opacity, false, clear);
                    highlight(
                        ui,
                        "Taskbar hover tint",
                        &mut s.task_hover,
                        &mut s.hover_rgb[0],
                    );
                });
                ui.card().w_fill().gap(4).children(|ui| {
                    ui.row().w_fill().children(|ui| {
                        ui.heading("Hidden icons popup");
                        ui.spacer();
                        ui.switch(&mut s.popup_clear, "Clear");
                    });
                    for (i, name) in [(1, "Border"), (2, "Fill")] {
                        ui.key(i, |ui| {
                            ui.row().w_fill().children(|ui| {
                                ui.switch(&mut s.on[i], name)
                                    .disabled(i == 2 && s.popup_clear);
                                ui.spacer();
                                picker(ui, s, i, name);
                            });
                            if i == 1 {
                                slider(ui, "Border width", &mut s.border_px, true, !s.on[1]);
                            } else {
                                let disabled = !s.popup_fill();
                                slider(ui, "Fill opacity", &mut s.fill_opacity, false, disabled);
                            }
                        });
                    }
                    highlight(
                        ui,
                        "Popup hover tint",
                        &mut s.popup_hover,
                        &mut s.hover_rgb[1],
                    );
                });
            };
            if compact {
                ui.scroll().fill().pr(10).gap(11).children(controls);
            } else {
                controls(ui);
            }
            ui.row().w_fill().children(|ui| {
                if ui.checkbox(&mut self.launch, "Run on startup").changed() {
                    unsafe {
                        set_startup(self.launch);
                        self.launch = startup();
                    }
                }
                ui.spacer();
                if ui.button("Reset style").ghost().w(108).clicked() {
                    *s = Style::default();
                }
            });
            if !compact {
                ui.spacer();
            }
            ui.row().w_fill().children(|ui| {
                if ui.button("Exit Subtle").outline().clicked() {
                    unsafe {
                        PostMessageW(self.owner, QUIT, 0, 0);
                    }
                    ui.close_window();
                }
                ui.spacer();
                if ui.button("Remove Subtle").ghost().clicked() {
                    match super::removal::Review::scan() {
                        Ok(review) => {
                            self.removal = Some(review);
                            ui.request_repaint();
                        }
                        Err(e) => unsafe { super::warn(&e) },
                    }
                }
                ui.spacer();
                ui.button("Update").primary().w(108).disabled(true);
            });
        });
        if *s != prev {
            let encoded = s.encode();
            let data = COPYDATASTRUCT {
                dwData: STYLE_DATA,
                cbData: encoded.len() as u32,
                lpData: encoded.as_ptr().cast_mut().cast(),
            };
            if unsafe { SendMessageW(self.owner, WM_COPYDATA, 0, &data as *const _ as isize) } == 0
            {
                *s = prev
            }
        }
    }
}
