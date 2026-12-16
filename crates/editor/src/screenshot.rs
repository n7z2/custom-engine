//! Screenshots.
//!
//! * **F12** saves the game view (the screen: the game camera's picture and,
//!   while playing, the screen widgets over it) to `screenshots/game-<time>.png`.
//! * `cargo run -p editor -- --screenshot out.png [--frames N]` waits N frames
//!   (default 90, so baking and the scene can settle), saves, and quits.
//!   Handy for checking visuals from a terminal or in CI.
//! * `--save-level FILE` saves the current level at frame 60 (testing).
//! * `--pick X,Y` simulates a viewport click at render-target pixel X,Y
//!   (at frame 60), to test selection without a mouse.
//!
//! * `--light-shapes` keeps the shapes of lights in the picture.
//!
//! * `--ui-screenshot out.png [--frames N]` saves the whole editor window
//!   instead, panels included.
//!
//! * `--folder "Meshes/Props"` opens a folder in the Content Browser, and
//!   `--select "Lamp"` selects an object by name, `--open "Lights,Props"`
//!   opens folders in the Outliner (all at frame 60). `--scale-lock` turns on
//!   the padlock of Details > Transform > Scale (Keep Proportions), and
//!   `--details-menu "Mass"` shows the right-click menu of the first row of
//!   Details with that name, `--details-section-menu "Transform"` that of a
//!   section's title, until a click;
//!   `--details-search "actor"` types that into Details' Search settings,
//!   `--details-only-modified` turns on its Only Changed Settings,
//!   `--details-settings` opens its settings dropdown (until a click),
//!   `--details-favourite "Transform/Location,Game Class > Lamp/Range"`
//!   pins those rows (section/name) for the run, and
//!   `--details-picker "texture"` opens the dropdown of that asset picker
//!   (`texture`, `model`, `video`, `sky_picture`, `particle_picture`, `sound
//!   placed`, `sound hit`, `sound footsteps`; an object picker's: `tv_camera`)
//!   until a click, and `--details-eyedropper "tv_camera"` turns on that object
//!   picker's eyedropper (Pick in the viewport); `--details-colour
//!   "light_colour"` opens the colour picker of that colour row (`material_colour`,
//!   `sky_above`, `particles_first`, `world_fog`..., the ids in `details`);
//!   `--details-element-menu "tags,1"` opens the dropdown (Insert, Delete,
//!   Duplicate) of that array's element (`array_field`; a class field's array
//!   is `class.<field>`: `"class.lines,3"`).
//!   `--hover X,Y`
//!   puts the mouse there in the window (logical pixels, from frame 60), to see
//!   what hovering shows (a tooltip: take the picture at `--frames 150`).
//!
//! * `--play` presses Play (at frame 60), to see the game's own classes at work:
//!   its widgets over the view, what they say.
//!
//! * `--asset-menu "Meshes/sofa.glb"` shows the right-click menu of a file or
//!   folder in the Content Browser (opening its folder), and
//!   `--delete-asset "Meshes/sofa.glb"` its Delete from Assets window, with what uses
//!   it (at frame 60). Nothing is deleted unless a button is clicked.
//!
//! * `--preview-game` turns on the viewport's Preview Game Resolution and
//!   `--screen-percentage 50` its Render Scale override (Options > Render Scale > Custom), for this run only;
//!   `--viewport-menu options` (or `screen-percentage`, with its submenu) shows
//!   the viewport's Options menu open, until a click.
//!
//! * `--float-tab "Properties"` floats tabs in windows of their own,
//!   `--close-tab "Scene"` closes them and `--open-tab "Assets"` opens them as
//!   the Window menu does (several: "Properties,Timeline"; at frame 60);
//!   `--menu file` (edit, window, tools, build, select, object, help) opens
//!   that menu of the top bar as a click would (`--window-menu`: Window);
//!   `--toolbar-menu mode` (create, play-options) opens that dropdown of the top
//!   bar the same way;
//!   `--content-drawer` opens the Content Drawer (so do `--folder`,
//!   `--asset-menu` and `--delete-asset` when the Content Browser isn't docked,
//!   until a click elsewhere); `--drawer-size 900x320` gives it that size and
//!   `--drawer-auto-hide` ticks its Auto-hide (for this run). Screenshot
//!   runs start from the default layout and don't save it (`layout`).
//!
//! * `--build-lighting` runs Build > Bake Lighting (at frame 60), and
//!   `--toasts` shows one toast of each kind (information, pending, success,
//!   fail) with texts the editor uses, to see how they look (`toast`).
//!
//! Bevy captures a frame before egui draws the panels. So for the whole window,
//! what egui is about to draw is copied to a second target, which is captured.

use std::path::{Path, PathBuf};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
        view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
    },
    window::PrimaryWindow,
};
use bevy_egui::{
    EguiContexts, EguiPostUpdateSet, EguiRenderOutput, EguiRenderToImage,
};
use ps2_engine::prelude::Ps2RenderTarget;

pub struct ScreenshotPlugin;

impl Plugin for ScreenshotPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AutoScreenshot::from_args())
            .add_systems(Update, (screenshot_hotkey, auto_screenshot));
        if std::env::args().any(|a| a == "--ui-screenshot") {
            app.add_systems(Startup, set_up_mirror).add_systems(
                PostUpdate,
                mirror_panels
                    .after(EguiPostUpdateSet::ProcessOutput)
                    .before(EguiPostUpdateSet::PostProcessOutput),
            );
        }
    }
}

/// A picture the panels are drawn into as well.
#[derive(Component)]
struct Mirror;

fn set_up_mirror(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = windows.single() else { return };
    let size = Extent3d {
        width: window.physical_width(),
        height: window.physical_height(),
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
    commands.spawn((Mirror, EguiRenderToImage::new(images.add(image))));
}

fn mirror_panels(
    window: Query<&EguiRenderOutput, (With<PrimaryWindow>, Without<Mirror>)>,
    mut mirror: Query<&mut EguiRenderOutput, With<Mirror>>,
) {
    if let (Ok(window), Ok(mut mirror)) = (window.single(), mirror.single_mut()) {
        *mirror = window.clone();
    }
}

fn save_pixels(data: &[u8], size: UVec2, path: &Path) -> Result<(), String> {
    // Rows may have padding at the end.
    let row = data.len() / size.y.max(1) as usize;
    let pixels = data.chunks(row).flat_map(|row| &row[..size.x as usize * 4]).copied().collect();
    let size = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let image = Image::new(
        size,
        TextureDimension::D2,
        pixels,
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
    image.to_rgb8().save(path).map_err(|e| e.to_string())
}

#[derive(Resource, Debug, Default)]
struct AutoScreenshot {
    path: Option<PathBuf>,
    frames: u32,
    elapsed: u32,
    requested: bool,
    pick: Option<Vec2>,
    save_level: Option<PathBuf>,
    folder: Option<String>,
    select: Option<String>,
    open: Option<String>,
    asset_menu: Option<String>,
    delete_asset: Option<String>,
    float_tab: Option<String>,
    close_tab: Option<String>,
    open_tab: Option<String>,
    content_drawer: bool,
    drawer_size: Option<String>,
    drawer_auto_hide: bool,
    play: bool,
    build_lighting: bool,
    toasts: bool,
    scale_lock: bool,
    details_menu: Option<String>,
    details_section_menu: Option<String>,
    details_search: Option<String>,
    details_only_modified: bool,
    details_settings: bool,
    details_favourites: Option<String>,
    details_picker: Option<String>,
    details_eyedropper: Option<String>,
    details_colour: Option<String>,
    details_element_menu: Option<String>,
    hover: Option<Vec2>,
}

impl AutoScreenshot {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let value_after = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        Self {
            path: value_after("--ui-screenshot").or(value_after("--screenshot")).map(PathBuf::from),
            folder: value_after("--folder"),
            select: value_after("--select"),
            open: value_after("--open"),
            asset_menu: value_after("--asset-menu"),
            delete_asset: value_after("--delete-asset"),
            float_tab: value_after("--float-tab"),
            close_tab: value_after("--close-tab"),
            open_tab: value_after("--open-tab"),
            play: args.iter().any(|a| a == "--play"),
            build_lighting: args.iter().any(|a| a == "--build-lighting"),
            toasts: args.iter().any(|a| a == "--toasts"),
            scale_lock: args.iter().any(|a| a == "--scale-lock"),
            details_menu: value_after("--details-menu"),
            details_section_menu: value_after("--details-section-menu"),
            details_search: value_after("--details-search"),
            details_only_modified: args.iter().any(|a| a == "--details-only-modified"),
            details_settings: args.iter().any(|a| a == "--details-settings"),
            details_favourites: value_after("--details-favourite"),
            details_picker: value_after("--details-picker"),
            details_eyedropper: value_after("--details-eyedropper"),
            details_colour: value_after("--details-colour"),
            details_element_menu: value_after("--details-element-menu"),
            hover: value_after("--hover").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            }),
            content_drawer: args.iter().any(|a| a == "--content-drawer"),
            drawer_size: value_after("--drawer-size"),
            drawer_auto_hide: args.iter().any(|a| a == "--drawer-auto-hide"),
            save_level: value_after("--save-level").map(PathBuf::from),
            pick: value_after("--pick").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            }),
            frames: value_after("--frames")
                .and_then(|f| f.parse().ok())
                .unwrap_or(90),
            ..default()
        }
    }
}

fn screenshots_dir() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../screenshots")
}

fn screenshot_hotkey(
    mut commands: Commands,
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    target: Res<Ps2RenderTarget>,
    mut state: ResMut<crate::ui::EditorState>,
) {
    let asked = std::mem::take(&mut state.take_screenshot);
    let typing = contexts.try_ctx_mut().is_some_and(|c| c.wants_keyboard_input());
    if !asked && (!keys.just_pressed(KeyCode::F12) || typing) {
        return;
    }
    let dir = screenshots_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        error!("Can't create {}: {e}", dir.display());
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("game-{stamp}.png"));
    info!("Saving screenshot to {}", path.display());
    commands
        .spawn(Screenshot::image(target.screen.clone()))
        .observe(save_to_disk(path));
}

fn auto_screenshot(
    mut commands: Commands,
    mut auto: ResMut<AutoScreenshot>,
    target: Res<Ps2RenderTarget>,
    mut state: ResMut<crate::ui::EditorState>,
    mut levels: EventWriter<ps2_engine::prelude::LevelCommand>,
    mirror: Query<&EguiRenderToImage, With<Mirror>>,
    objects: Query<(Entity, &Name), With<ps2_engine::prelude::LevelObject>>,
    mut mode: ResMut<NextState<ps2_engine::EngineMode>>,
    mut layout: ResMut<crate::layout::EditorLayout>,
    mut contexts: EguiContexts,
    (window, mut cursor, mut details): (
        Query<Entity, With<PrimaryWindow>>,
        EventWriter<bevy::window::CursorMoved>,
        ResMut<crate::details_view::DetailsViewOptions>,
    ),
) {
    if let (Some(position), Ok(window), 60..=63) = (auto.hover, window.single(), auto.elapsed) {
        cursor.write(bevy::window::CursorMoved { window, position, delta: None });
    }
    if auto.elapsed == 60 {
        if let Some(ctx) = contexts.try_ctx_mut().filter(|_| auto.scale_lock) {
            let id = bevy_egui::egui::Id::new(crate::details::PRESERVE_SCALE_RATIO);
            ctx.data_mut(|d| d.insert_temp(id, true));
        }
        if let (Some(ctx), Some(name)) = (contexts.try_ctx_mut(), &auto.details_menu) {
            crate::property_menu::open_menu_of(ctx, name);
        }
        if let (Some(ctx), Some(title)) = (contexts.try_ctx_mut(), &auto.details_section_menu) {
            crate::property_menu::open_section_menu_of(ctx, title);
        }
        if let Some(ctx) = contexts.try_ctx_mut().filter(|_| auto.details_settings) {
            crate::details_view::open_settings(ctx);
        }
        if let (Some(ctx), Some(id)) = (contexts.try_ctx_mut(), &auto.details_picker) {
            crate::asset_picker::open_picker_of(ctx, id);
        }
        if let (Some(ctx), Some(id)) = (contexts.try_ctx_mut(), &auto.details_eyedropper) {
            crate::object_picker::start_eyedropper_of(ctx, id);
        }
        if let (Some(ctx), Some(id)) = (contexts.try_ctx_mut(), &auto.details_colour) {
            crate::colour_picker::open_of(ctx, id);
        }
        let element = auto.details_element_menu.as_deref().and_then(|v| v.split_once(','));
        if let (Some(ctx), Some((array, index))) = (contexts.try_ctx_mut(), element) {
            match index.trim().parse() {
                Ok(index) => crate::array_field::open_element_menu_of(ctx, array.trim(), index),
                Err(_) => warn!("--details-element-menu wants an array and an index: \"tags,1\""),
            }
        }
        let tabs = |names: &Option<String>| {
            let names: Vec<String> = names.iter().flat_map(|n| n.split(',')).map(str::to_owned).collect();
            names.into_iter().filter_map(|n| {
                let tab = crate::layout::EditorTab::from_name(&n);
                if tab.is_none() {
                    warn!("No tab called {n}");
                }
                tab
            }).collect::<Vec<_>>()
        };
        for tab in tabs(&auto.float_tab) {
            layout.float(tab);
        }
        for tab in tabs(&auto.close_tab) {
            layout.close(tab);
        }
        for tab in tabs(&auto.open_tab) {
            layout.open(tab);
        }
        let browsing = auto.folder.is_some() || auto.asset_menu.is_some() || auto.delete_asset.is_some();
        if auto.content_drawer || browsing {
            layout.show_content_browser();
        }
        if let Some((w, h)) = auto.drawer_size.as_deref().and_then(|s| s.split_once('x')) {
            layout.drawer_settings.width = w.trim().parse().ok();
            layout.drawer_settings.height = h.trim().parse().ok();
        }
        if auto.drawer_auto_hide {
            layout.drawer_settings.auto_hide = true;
        }
        if auto.play {
            mode.set(ps2_engine::EngineMode::Playing);
        }
        if let Some(find) = &auto.details_search {
            state.details_search = find.clone();
        }
        if auto.details_only_modified {
            details.only_modified = true;
        }
        for row in auto.details_favourites.iter().flat_map(|f| f.split(',')) {
            if let Some((section, name)) = row.split_once('/') {
                details.favourites.insert(crate::details_view::Favourite::new(section.trim(), name.trim()));
            }
        }
        if let Some(folder) = &auto.folder {
            state.content.show(folder);
        }
        for folder in auto.open.iter().flat_map(|f| f.split(',')) {
            state.outliner.open_folder(folder.trim());
        }
        if let Some(name) = &auto.select {
            // Several: "Fridge,Sofa".
            let find = |name: &str| objects.iter().find(|(_, n)| n.as_str() == name.trim());
            state.selected.set(name.split(',').filter_map(find).map(|(e, _)| e));
        }
        if let Some(path) = &auto.asset_menu {
            state.content.show(crate::content::parent(path));
            state.content.open_menu(path);
        }
        if let Some(path) = auto.delete_asset.clone() {
            state.content.show(crate::content::parent(&path));
            commands.queue(move |world: &mut World| crate::content::ask_delete(world, path));
        }
        if let Some(path) = auto.save_level.clone() {
            levels.write(ps2_engine::prelude::LevelCommand::Save(path));
        }
        if auto.build_lighting {
            commands.queue(|world: &mut World| crate::menu::run(world, crate::menu::MenuCommand::BakeLighting));
        }
        if auto.toasts {
            use crate::toast::ToastKind;
            let toasts = &mut state.toasts;
            toasts.info("Undo: Move Sofa");
            toasts.push(ToastKind::Success, "Saved Apartment", "Apartment.level.ron");
            toasts.fail("Can't save the asset: the folder is read-only");
            toasts.pending("Baking Walk");
        }
        if let Some(pick) = auto.pick {
            info!("Simulated viewport click at {pick}");
            state.pending_pick = Some(pick);
        }
    }
    let Some(path) = auto.path.clone() else {
        if auto.elapsed <= 60 {
            auto.elapsed += 1;
        }
        return;
    };
    state.game_view = mirror.is_empty() && !std::env::args().any(|a| a == "--light-shapes");
    auto.elapsed += 1;
    if auto.requested || auto.elapsed < auto.frames {
        return;
    }
    auto.requested = true;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    info!("Auto screenshot → {}", path.display());
    if let Ok(mirror) = mirror.single() {
        commands.spawn(Readback::texture(mirror.handle.clone())).observe(
            move |done: Trigger<ReadbackComplete>,
                  windows: Query<&Window, With<PrimaryWindow>>,
                  mut exit: EventWriter<AppExit>| {
                let Ok(window) = windows.single() else { return };
                match save_pixels(&done.0, window.physical_size(), &path) {
                    Ok(()) => exit.write(AppExit::Success),
                    Err(e) => {
                        error!("Can't save {}: {e}", path.display());
                        exit.write(AppExit::error())
                    }
                };
            },
        );
        return;
    }
    commands
        .spawn(Screenshot::image(target.screen.clone()))
        .observe(save_to_disk(path))
        .observe(|_: Trigger<ScreenshotCaptured>, mut exit: EventWriter<AppExit>| {
            exit.write(AppExit::Success);
        });
}
