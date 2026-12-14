//! Widgets shown by game code (`widgets.show`), like Unreal's `CreateWidget`
//! and `AddToViewport`, on the screen ([`Ps2ScreenCamera`]) at its own size. The
//! widget's entity is its handle: `widgets.set_part_text` changes its parts by
//! name, `widgets.hide` takes it away, and all of them go when play stops.

use bevy::prelude::*;

use super::{
    build::show_widgets,
    world::{WidgetFile, WidgetFiles, WidgetPanel},
    ShownWidget, WidgetLibrary, WidgetPart,
};
use crate::{
    actor::{PlaySet, StopSet},
    render::Ps2ScreenCamera,
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, show_on_screen.after(PlaySet::Camera).run_if(in_state(EngineMode::Playing)))
        .add_systems(PostUpdate, set_texts.after(show_widgets).before(bevy::ui::UiSystem::Prepare))
        .add_systems(OnExit(EngineMode::Playing), hide_all.after(StopSet::EndPlay).before(StopSet::Restore));
}

/// Where game code shows a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum WidgetSpace {
    /// Over the player's view, on the screen at its own size, in front of World
    /// Settings' screen widgets.
    #[default]
    Screen,
}

/// On a widget shown by game code: its file, and when it was shown (later ones
/// in front).
#[derive(Component, Clone, Debug, PartialEq)]
pub struct CodeWidget {
    /// In `assets/`.
    pub path: String,
    pub order: u32,
}

/// Text that game code put in a widget's parts, by part name. Put back each
/// time the widget is built again.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct WidgetTexts(pub Vec<(String, String)>);

/// In front of World Settings' widgets, which count up from 0.
const FRONT: i32 = 1000;

/// Shows `path` and gives its handle. On the screen as soon as there is one.
pub fn show(world: &mut World, path: &str, space: WidgetSpace) -> Entity {
    let WidgetSpace::Screen = space;
    let mut shown = world.query::<&CodeWidget>();
    let order = shown.iter(world).map(|w| w.order + 1).max().unwrap_or(0);
    let code = CodeWidget { path: path.to_owned(), order };
    world.spawn((Name::new(format!("Widget: {path}")), code, GlobalZIndex(FRONT + order as i32))).id()
}

/// Takes away a widget that game code showed; anything else is left alone.
pub fn hide(world: &mut World, widget: Entity) {
    if world.get::<CodeWidget>(widget).is_some() {
        world.despawn(widget);
    }
}

/// Puts `text` in the widget's parts named `part`. Nothing if the widget is gone.
/// `widget` is one that code showed, or a widget placed in the level (its object).
pub fn set_text(world: &mut World, widget: Entity, part: &str, text: &str) {
    for shown in placed_widget(world, widget) {
        set_text(world, shown, part, text);
    }
    let Ok(mut entity) = world.get_entity_mut(widget) else { return };
    if entity.get::<ShownWidget>().is_none() && entity.get::<CodeWidget>().is_none() {
        return;
    }
    let mut texts = entity.entry::<WidgetTexts>().or_default().into_mut();
    match texts.0.iter_mut().find(|(name, _)| name == part) {
        Some((_, old)) if old == text => {}
        Some((_, old)) => *old = text.to_owned(),
        None => texts.0.push((part.to_owned(), text.to_owned())),
    }
}

/// Puts code's widgets on the screen, again if its camera changes.
fn show_on_screen(
    mut commands: Commands,
    mut library: ResMut<WidgetLibrary>,
    cameras: Query<Entity, With<Ps2ScreenCamera>>,
    widgets: Query<(Entity, &CodeWidget, Option<&WidgetFile>)>,
) {
    let Some(camera) = cameras.iter().next() else { return };
    for (entity, code, file) in &widgets {
        if file.is_some_and(|f| f.camera == camera) {
            continue;
        }
        let widget = library.get(&code.path).unwrap_or_default();
        commands.entity(entity).insert((ShownWidget { widget, camera }, WidgetFile { camera, path: code.path.clone() }));
    }
}

/// Keeps parts showing the text code gave them, also after the widget is built again.
fn set_texts(
    widgets: Query<(Entity, &WidgetTexts)>,
    children: Query<&Children>,
    parts: Query<&WidgetPart>,
    mut texts: Query<&mut Text>,
) {
    let mut put = |entity: Entity, text: &str| {
        if let Ok(mut old) = texts.get_mut(entity) {
            if old.0 != text {
                old.0 = text.to_owned();
            }
        }
    };
    for (widget, wanted) in &widgets {
        for entity in children.iter_descendants(widget) {
            let Ok(part) = parts.get(entity) else { continue };
            let Some((_, text)) = wanted.0.iter().find(|(name, _)| *name == part.name) else { continue };
            put(entity, text);
            // Text with an outline is held with its copies; a button's own words.
            for child in children.get(entity).into_iter().flatten() {
                if !parts.contains(*child) {
                    put(*child, text);
                }
            }
        }
    }
}

/// The shown widget of a widget placed in the level, if `object` is one.
fn placed_widget(world: &World, object: Entity) -> Vec<Entity> {
    let Some(children) = world.get::<Children>(object) else { return Vec::new() };
    children
        .iter()
        .filter(|c| world.get::<WidgetPanel>(*c).is_some())
        .filter_map(|c| world.get::<WidgetFiles>(c))
        .flat_map(|files| files.iter())
        .collect()
}

/// Code's widgets go; text code put in other widgets goes too, and they are
/// built again as their files say.
fn hide_all(
    mut commands: Commands,
    widgets: Query<Entity, With<CodeWidget>>,
    mut written: Query<(Entity, &mut ShownWidget), (With<WidgetTexts>, Without<CodeWidget>)>,
) {
    for entity in &widgets {
        commands.entity(entity).despawn();
    }
    for (entity, mut shown) in &mut written {
        commands.entity(entity).remove::<WidgetTexts>();
        shown.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        testing::test_app_with,
        widget::{Outline, Widget, WidgetPlugin},
    };
    use bevy::{
        asset::RenderAssetUsages,
        render::{
            camera::RenderTarget,
            render_resource::{Extent3d, TextureDimension, TextureFormat},
        },
        state::state::NextState,
    };

    fn screen(app: &mut App) -> Entity {
        let size = Extent3d { width: 1280, height: 720, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        let target = RenderTarget::Image(picture.into());
        app.world_mut().spawn((Ps2ScreenCamera, Camera { target, ..default() })).id()
    }

    /// The clock's text, and its outline copies'.
    fn clock(app: &mut App) -> (Vec<String>, Vec<String>) {
        let mut texts = app.world_mut().query::<(&Text, Has<Outline>)>();
        let (mut words, mut outline) = (vec![], vec![]);
        for (text, is_outline) in texts.iter(app.world()) {
            if is_outline { &mut outline } else { &mut words }.push(text.0.clone());
        }
        (words, outline)
    }

    #[test]
    fn code_shows_hides_and_writes_in_widgets() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        let path = "widgets/clock.widget.ron";
        let widget = r#"(root: (name: "Clock", kind: Text((text: "00:00", outline: Some((0.0, 0.0, 0.0, 1.0))))))"#;
        app.world_mut().resource_mut::<WidgetLibrary>().insert(path, Widget::from_ron(widget).unwrap());

        // Shown before there's a player view, as from `on_begin`.
        let first = show(app.world_mut(), path, WidgetSpace::Screen);
        set_text(app.world_mut(), first, "Clock", "03:14");
        app.update();
        assert!(app.world().get::<ShownWidget>(first).is_none(), "no screen yet");

        let camera = screen(&mut app);
        app.update();
        app.update();
        assert_eq!(app.world().get::<ShownWidget>(first).map(|s| s.camera), Some(camera));
        assert_eq!(app.world().get::<GlobalZIndex>(first), Some(&GlobalZIndex(FRONT)));
        let (words, outline) = clock(&mut app);
        assert_eq!(words, ["03:14"]);
        assert_eq!(outline, vec!["03:14"; 8], "the outline too");

        // A later one goes in front.
        let second = show(app.world_mut(), path, WidgetSpace::Screen);
        app.update();
        assert_eq!(app.world().get::<GlobalZIndex>(second), Some(&GlobalZIndex(FRONT + 1)));
        assert_eq!(clock(&mut app).0.len(), 2);
        hide(app.world_mut(), second);
        app.update();
        assert_eq!(clock(&mut app).0, ["03:14"]);

        // The file saved again: built again, still with code's text.
        set_text(app.world_mut(), first, "Clock", "03:15");
        let bigger = widget.replace("00:00", "00:00:00");
        app.world_mut().resource_mut::<WidgetLibrary>().insert(path, Widget::from_ron(&bigger).unwrap());
        app.update();
        app.update();
        assert_eq!(clock(&mut app).0, ["03:15"]);

        // Hiding leaves other widgets alone; stopping takes code's away.
        hide(app.world_mut(), camera);
        assert!(app.world().get_entity(camera).is_ok());
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Editing);
        app.update();
        assert!(app.world().get_entity(first).is_err());
        assert!(clock(&mut app).0.is_empty());
    }
}
