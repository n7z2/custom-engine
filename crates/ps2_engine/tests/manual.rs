//! The examples in `docs/manual`, so they keep compiling and doing what the
//! manual says. When a page changes, change this too.

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use ps2_engine::{
    prelude::*,
    testing::{floor, run, test_app_with},
};
use serde::{Deserialize, Serialize};

/// Uses every example from Actor.md and ActorContext.md.
#[derive(Component, Default, Serialize, Deserialize)]
#[serde(default)]
#[require(Character)]
struct Example {
    on: bool,
    door: String,
    radio: String,
    /// Sound file or folder.
    knock_sound: String,
    whisper: String,
    scream: String,
    #[serde(skip)]
    events: Vec<String>,
    #[serde(skip)]
    spawned: Option<Entity>,
}

impl Actor for Example {
    fn begin_play(&mut self, ctx: &mut ActorContext) {
        ctx.after(0.2, "scare");

        // ActorContext.md: spawn
        let kind = ObjectKind::Mannequin;
        let at = Transform::from_translation(ctx.position() + Vec3::X);
        let ghost = ctx.spawn(&LevelObjectData::new("Ghost", at, kind));
        self.spawned = Some(ghost);
    }

    fn tick(&mut self, ctx: &mut ActorContext) {
        // Actor.md: tick
        let mut t = ctx.transform();
        t.rotate_y(1.0 * ctx.dt());
        ctx.set_transform(t);

        // ActorContext.md
        let _glow = (ctx.time() * 3.0).sin() * 0.5 + 0.5;
        if ctx.key_pressed(KeyCode::KeyQ) || ctx.key_just_pressed(KeyCode::KeyQ) {}
        if let Some(door) = ctx.find(&self.door) {
            ctx.send(door, "open");
        }
        let other = ctx.entity();
        let speed = ctx.get::<Character>(other).map_or(0.0, |c| c.walk_speed);
        assert!(speed > 0.0);
        let me = ctx.entity();
        if let Some(mut character) = ctx.get_mut::<Character>(me) {
            character.walk_speed = 4.0;
        }
        if let Some(player) = ctx.player() {
            if ctx.distance_to(player) < 2.0 {
                ctx.send(ctx.entity(), "too_close");
            }
        }
        if let Some(at) = ctx.player().and_then(|p| ctx.position_of(p)) {
            ctx.walk_to(at, 1.2);
        }
        if ctx.seen_by_player() {
            ctx.walk(Vec3::ZERO);
        }
        if let Some(radio) = ctx.find(&self.radio) {
            ctx.start_sound(radio);
            ctx.stop_sound(radio, 1.0);
        }
        let _ = ctx.can_see(me);

        // ActorContext.md: rays and the view
        if let Some(hit) = ctx.look_ray(2.5) {
            if ctx.has_tag(hit.object, "Door") && ctx.key_just_pressed(KeyCode::KeyE) {
                ctx.send(hit.object, "use");
            }
        }
        let from = ctx.position() + Vec3::Y;
        if let Some(hit) = ctx.ray(from, Vec3::NEG_Y, 3.0) {
            assert!(hit.distance <= 3.0 && hit.normal.y > 0.9, "the floor: {hit:?}");
            self.events.push("floor".into());
        }
        let _ = ctx.ray_ignoring(from, Vec3::X, 5.0, &[me]);
        let view = ctx.view_transform();
        let _held_at = view.translation + view.forward() * 0.6;
        if let Some(ghost) = self.spawned {
            ctx.set_solid(ghost, false);
            ctx.add_tag(ghost, "Held");
            ctx.remove_tag(ghost, "Held");
        }
        if let Some(bounds) = ctx.bounds_of(ctx.entity()) {
            let _bottom = bounds.center.y - bounds.half_size.y;
        }
        // Room for a 30 cm box on the floor in front?
        let spot = ctx.position() + Vec3::new(0.0, 0.16, -1.0);
        let _free = ctx.overlap_box(spot, Vec3::splat(0.15), Quat::IDENTITY, &[]).is_empty();
        if let (Some(held), Some(view)) = (self.spawned, ctx.view()) {
            // Carried below the middle of the view, half a metre ahead.
            ctx.attach(held, view, Transform::from_xyz(0.0, -0.2, -0.5));
            ctx.detach(held);
        }
    }

    fn on_event(&mut self, ctx: &mut ActorContext, event: &str, _from: Entity) {
        self.events.push(event.to_owned());
        match event {
            "lights_off" => self.on = false,
            "scare" => {
                ctx.play_sound(&self.scream);
                if let Some(ghost) = self.spawned.take() {
                    ctx.destroy(ghost);
                }
            }
            "use" => self.used(ctx),
            _ => {}
        }
    }
}

impl Example {
    /// Actor.md: on_event, "use" sent by the game's own E.
    fn used(&mut self, ctx: &mut ActorContext) {
        ctx.play_sound(&self.knock_sound);
        self.on = !self.on;
        if self.on {
            ctx.after(2.0, "close_again");
        }
        let mut sound = SoundSource::once(&self.whisper);
        sound.volume = 0.5;
        sound.bus = SoundBus::Voice;
        ctx.play_sound_with(sound, SoundPlace::Everywhere);

        // ActorContext.md: set_vhs, Vhs.md
        ctx.set_vhs(Some(VhsLook::camcorder()));
        let look = VhsLook { label: "TAPE 3".into(), date: "OCT. 31 1998".into(), clock: "23:58:00".into(), ..VhsLook::old_tape() };
        ctx.set_vhs(Some(look));
        ctx.set_vhs(None);

        // ActorContext.md: set_draw_mode, set_show_flag
        if ctx.key_just_pressed(KeyCode::F6) {
            let next = if ctx.draw_mode() == DrawMode::Wireframe { DrawMode::Lit } else { DrawMode::Wireframe };
            ctx.set_draw_mode(next);
        }
        ctx.set_draw_mode(DrawMode::LightingOnly);
        assert_eq!(ctx.draw_mode(), DrawMode::LightingOnly);
        ctx.set_draw_mode(DrawMode::Lit);
        ctx.set_show_flag(ShowFlag::Fog, false);
        ctx.set_show_flag(ShowFlag::Particles, false);
        assert!(!ctx.show_flag(ShowFlag::Fog) && ctx.show_flag(ShowFlag::Sky));
        ctx.set_show_flag(ShowFlag::Fog, true);
        ctx.set_show_flag(ShowFlag::Particles, true);

        // Characters.md
        let me = ctx.entity();
        if let Some(mut pawn) = ctx.get_mut::<Pawn>(me) {
            pawn.run = true;
            pawn.jump = true;
        }
        if let Some(player) = ctx.player() {
            if let Some(mut controller) = ctx.get_mut::<PlayerController>(player) {
                controller.view = ViewMode::ThirdPerson;
            }
        }
    }
}

#[test]
fn the_manual_examples_work() {
    let mut app = test_app_with(60.0, |app: &mut App| {
        app.add_actor::<Example>();
    });
    spawn_object(app.world_mut(), &floor());
    let object = LevelObjectData::new("Example", Transform::from_xyz(0.0, 0.0, 0.0), ObjectKind::Mannequin)
        .with_actor(ActorData::new("Example"));
    let example = spawn_object(app.world_mut(), &object);
    run(&mut app, 0.5);

    let world = app.world_mut();
    let events = &world.get::<Example>(example).expect("the class runs").events;
    assert!(events.iter().any(|e| e == "scare"), "after() came back: {events:?}");
    assert!(events.iter().any(|e| e == "floor"), "ray() found the floor: {events:?}");
    assert_eq!(world.get::<Character>(example).unwrap().walk_speed, 4.0, "get_mut changed it");
    let ghosts = world
        .query::<(&Name, Has<bevy::ecs::entity_disabling::Disabled>)>()
        .iter(world)
        .filter(|(n, _)| n.as_str() == "Ghost")
        .map(|(_, disabled)| disabled)
        .collect::<Vec<_>>();
    assert_eq!(ghosts, [true], "spawned, then destroyed");
}

/// The examples from Widget.md.
#[test]
fn the_widget_examples_work() {
    use ps2_engine::widget::*;
    let file = r#"(
        design_height: 480.0,
        root: (
            kind: Canvas,
            children: [
                (
                    name: "Clock",
                    kind: Text((text: "03:14:07", size: 18.0, shadow: Some((offset: (1.5, 1.5))))),
                    layout: (anchor: BottomLeft, offset: (16.0, -16.0)),
                ),
                (
                    name: "RecDot",
                    kind: Border(background: (0.9, 0.08, 0.05, 1.0), corners: 6.0),
                    layout: (anchor: TopRight, offset: (-16.0, 16.0), width: Px(12.0), height: Px(12.0)),
                ),
            ],
        ),
    )"#;
    let widget = Widget::from_ron(file).unwrap();
    let path = std::env::temp_dir().join(format!("manual-{}.widget.ron", std::process::id()));
    widget.save(&path).unwrap();
    assert_eq!(Widget::load(&path).unwrap(), widget);
    let _ = std::fs::remove_file(&path);

    let built = Element::new("Battery", ElementKind::Border { background: [0.0; 4], edge: [1.0; 4], edge_width: 2.0, corners: 0.0 })
        .with_layout(Layout::sized(32.0, 14.0))
        .with_children([Element::new("Cells", ElementKind::Spacer)]);
    assert_eq!(built.count(), 2);
    assert_eq!(Layout::at(Anchor::TopRight, [-16.0, 16.0]).offset, [-16.0, 16.0]);

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), WidgetPlugin)).init_asset::<Image>();
    let camera = app.world_mut().spawn(Camera::default()).id();
    // No window here, so give the camera a picture to draw on.
    let size = bevy::render::render_resource::Extent3d { width: 640, height: 448, depth_or_array_layers: 1 };
    let picture = Image::new_fill(
        size,
        bevy::render::render_resource::TextureDimension::D2,
        &[0; 4],
        bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    );
    let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
    app.world_mut().get_mut::<Camera>(camera).unwrap().target = bevy::render::camera::RenderTarget::Image(picture.into());
    let shown = app.world_mut().spawn(ShownWidget { widget, camera }).id();
    app.update();
    let mut parts = app.world_mut().query::<&WidgetPart>();
    let names: Vec<String> = parts.iter(app.world()).map(|p| p.name.clone()).filter(|n| !n.is_empty()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    app.world_mut().entity_mut(shown).despawn();
    app.update();
    assert_eq!(parts.iter(app.world()).count(), 0);

    // Changing a widget's elements.
    let mut options = Widget::from_ron(
        r#"(root: (kind: Canvas, children: [(name: "Back", kind: Button(())), (name: "Title", kind: Text((text: "OPTIONS")))]))"#,
    )
    .unwrap();
    if let Some(path) = options.find("Back") {
        options.remove(&path);
    }
    let quit = Element::new("Quit", ElementKind::Button(ButtonLook::default()));
    options.insert(&[], 0, quit);
    let names: Vec<&str> = options.root.children.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Quit", "Title"]);

    // Widgets inside widgets.
    let battery = Widget::from_ron(r#"(root: (name: "Battery", kind: Border(), children: [(name: "Cell3", kind: Spacer)]))"#).unwrap();
    let camcorder =
        Widget::from_ron(r#"(root: (kind: Canvas, children: [(kind: Widget(path: "widgets/battery.widget.ron"))]))"#).unwrap();
    assert_eq!(camcorder.includes(), ["widgets/battery.widget.ron"]);
    let whole = camcorder.expanded(&mut |path| (path == "widgets/battery.widget.ron").then(|| battery.clone()));
    assert!(whole.find("Cell3").is_some());
    app.world_mut().resource_mut::<WidgetLibrary>().insert("widgets/battery.widget.ron", battery);

    // Animations: the widget playing them is the ShownWidget's entity.
    fn fade_out_the_menu(mut players: Query<&mut WidgetPlayer>, menu: Single<Entity, With<ShownWidget>>) {
        if let Ok(mut player) = players.get_mut(*menu) {
            player.play("FadeOut");
        }
    }
    let menu = Widget::from_ron(
        r#"(root: (kind: Canvas), animations: [(name: "FadeOut", tracks: [(part: "Root", change: Fade(from: 1.0, to: 0.0))])])"#,
    )
    .unwrap();
    let shown_menu = app.world_mut().spawn(ShownWidget { widget: menu, camera }).id();
    app.update();
    app.world_mut().run_system_once(fade_out_the_menu).unwrap();
    assert!(app.world().get::<WidgetPlayer>(shown_menu).unwrap().is_playing("FadeOut"));
    app.world_mut().entity_mut(shown_menu).despawn();

    // WidgetEvent: the keypad example.
    #[derive(Resource, Default)]
    struct Opened(bool);
    fn keypad(mut events: EventReader<WidgetEvent>, mut opened: ResMut<Opened>) {
        for event in events.read() {
            match (event.part.as_str(), &event.says) {
                ("Key1", WidgetSays::Clicked) => info!("1 pressed"),
                ("Code", WidgetSays::Sent(code)) if code == "1998" => opened.0 = true,
                _ => {}
            }
        }
    }
    app.init_resource::<Opened>().add_systems(Update, keypad);
    let says = WidgetSays::Sent("1998".into());
    app.world_mut().send_event(WidgetEvent { widget: shown, part: "Code".into(), says });
    app.update();
    assert!(app.world().resource::<Opened>().0);
}

/// Widget.md, "Pressing its buttons with E".
#[derive(Component, Default, Serialize, Deserialize)]
#[serde(default)]
struct Panel {
    beep: String,
}

impl Actor for Panel {
    const TICKS: bool = false;

    fn on_event(&mut self, ctx: &mut ActorContext, event: &str, _from: Entity) {
        if event == "Clicked Key1" {
            ctx.play_sound(&self.beep);
        }
    }
}

#[test]
fn widget_button_example_is_a_class() {
    // That the events arrive is tested in the engine (widget::world) and with
    // the Apartment's C++ Keypad; this keeps the example compiling.
    let mut app = test_app_with(60.0, |app: &mut App| {
        app.add_actor::<Panel>();
    });
    app.update();
}
