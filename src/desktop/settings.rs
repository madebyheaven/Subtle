use super::{set_startup, startup, PostMessageW, SendMessageW, Style, Win, QUIT, UPDATE};
use cpui::{
    App, Appearance, Bitmap, Color, ColorStop, Font, FontSpec, GradientShape, Options, Rect,
    Sizing, Ui,
};

struct Settings {
    owner: Win,
    style: Style,
    launch: bool,
}

pub fn show(owner: Win, style: Style, launch: bool) -> Result<(), cpui::Error> {
    let options = Options::new("Subtle settings")
        .appearance(Appearance::System)
        .size(470, 566)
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
        .disabled(index == 0 && s.clear())
        .changed()
    {
        let channel = |v: f32| (v * 255.).round() as u32;
        s.rgb[index] = (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b);
        s.on[index] = true;
    }
}
fn preview(ui: &mut Ui<'_>, s: Style) {
    ui.canvas(Sizing::FILL, 134).paint(move |p| {
        let (w, h) = p.size();
        let c = Color::hex;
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
                c(s.rgb[0]),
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
            p.rounded(Rect::new(x, h - 29., 18., 18.), 5., c(*color));
        }
        let l = w - 101.;
        // The sample flyout floats above the chevron. The status row stays separate.
        let x = w - 154.;
        let y = h - 123.;
        if s.on[1] {
            p.rounded(Rect::new(x - 2., y - 2., 146., 76.), 11., c(s.rgb[1]));
        }
        p.rounded(
            Rect::new(x, y, 142., 72.),
            9.,
            if s.on[2] {
                c(s.rgb[2])
            } else if p.theme().is_dark() {
                c(0x282a30)
            } else {
                c(0xf4f4f7)
            },
        );
        for (i, color) in [
            0x68d7ff, 0x73e499, 0xf7f5e9, 0xac89ed, 0x88cb69, 0xf29176, 0x6399ed,
        ]
        .iter()
        .enumerate()
        {
            let a = x + 12. + (i % 5) as f32 * 26.;
            let b = y + 15. + (i / 5) as f32 * 27.;
            p.rounded(
                Rect::new(a, b, 14., 14.),
                if i % 2 == 0 { 7. } else { 3. },
                c(*color),
            );
            p.line((a + 4., b + 9.), (a + 10., b + 5.), 2., c(0x273647));
        }
        let bg = if s.clear() { 0x223b53 } else { s.rgb[0] };
        let ink = if ((bg >> 8) & 255) > 150 {
            c(0x172335)
        } else {
            c(0xffffff)
        };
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
        let prev = self.style;
        let s = &mut self.style;
        ui.column().fill().p(20).gap(11).children(|ui| {
            ui.title("Subtle");
            preview(ui, *s);
            ui.card().w_fill().gap(10).children(|ui| {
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
            });
            ui.card().w_fill().gap(10).children(|ui| {
                ui.heading("Hidden icons popup");
                for (i, name) in [(1, "Border"), (2, "Fill")] {
                    ui.key(i, |ui| {
                        ui.row().w_fill().children(|ui| {
                            ui.switch(&mut s.on[i], name);
                            ui.spacer();
                            picker(ui, s, i, name);
                        });
                    });
                }
            });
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
            ui.spacer();
            ui.row().w_fill().children(|ui| {
                if ui.button("Exit Subtle").outline().clicked() {
                    unsafe {
                        PostMessageW(self.owner, QUIT, 0, 0);
                    }
                    ui.close_window();
                }
                ui.spacer();
                ui.button("Update").primary().w(108).disabled(true);
            });
        });
        if *s != prev {
            let (a, b) = s.pack();
            if unsafe { SendMessageW(self.owner, UPDATE, a, b) } == 0 {
                *s = prev
            }
        }
    }
}
