//! Screen space: widgets over the player's view while playing, chosen in World
//! Settings ([`Ps2Environment::screen_widgets`]).

use bevy::prelude::*;

use super::{
    world::{show_widget_file, WidgetFile},
    WidgetLibrary,
};
use crate::{
    actor::PlaySet,
    player::PlayerCamera,
    render::{Ps2Camera, Ps2Environment},
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(OnExit(EngineMode::Playing), hide_screen_widgets).add_systems(
        Update,
        show_screen_widgets.after(PlaySet::Camera).run_if(in_state(EngineMode::Playing)),
    );
}

/// On a widget shown over the player's view from World Settings: its place in
/// the list.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ScreenWidget(pub usize);

/// Keeps the player's view showing World Settings' widgets: shown once there's
/// a player camera, again when the list or the camera changes. Each is read
/// again when its file is saved, like every [`WidgetFile`].
fn show_screen_widgets(
    mut commands: Commands,
    environment: Res<Ps2Environment>,
    mut library: ResMut<WidgetLibrary>,
    cameras: Query<Entity, (With<PlayerCamera>, With<Ps2Camera>)>,
    shown: Query<(Entity, &ScreenWidget, &WidgetFile)>,
) {
    let camera = cameras.iter().next();
    let mut now: Vec<_> = shown.iter().collect();
    now.sort_by_key(|(_, place, _)| place.0);
    let wanted = &environment.screen_widgets;
    let same = now.len() == wanted.len()
        && now.iter().zip(wanted).all(|((_, _, file), path)| Some(file.camera) == camera && &file.path == path);
    if same {
        return;
    }
    for (entity, ..) in now {
        commands.entity(entity).despawn();
    }
    let Some(camera) = camera else { return };
    for (place, path) in wanted.iter().enumerate() {
        let widget = show_widget_file(&mut commands, &mut library, camera, path);
        // Later ones in front.
        commands.entity(widget).insert((ScreenWidget(place), GlobalZIndex(place as i32)));
    }
}

fn hide_screen_widgets(mut commands: Commands, shown: Query<Entity, With<ScreenWidget>>) {
    for entity in &shown {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        render::Ps2Camera,
        testing::test_app_with,
        widget::{ShownWidget, Widget, WidgetPlugin, WidgetRoot},
    };
    use bevy::{
        asset::RenderAssetUsages,
        render::{
            camera::RenderTarget,
            render_resource::{Extent3d, TextureDimension, TextureFormat},
        },
        state::state::NextState,
    };

    fn player_view(app: &mut App) -> Entity {
        let size = Extent3d { width: 640, height: 448, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        let target = RenderTarget::Image(picture.into());
        app.world_mut().spawn((PlayerCamera, Ps2Camera, Camera { target, ..default() })).id()
    }

    fn shown(app: &mut App) -> Vec<(usize, String, Entity)> {
        let mut query = app.world_mut().query::<(&ScreenWidget, &WidgetFile, &ShownWidget)>();
        let mut all: Vec<_> = query.iter(app.world()).map(|(p, f, s)| (p.0, f.path.clone(), s.camera)).collect();
        all.sort();
        all
    }

    #[test]
    fn world_settings_widgets_show_over_the_players_view() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        let (rec, clock) = ("widgets/rec.widget.ron", "widgets/clock.widget.ron");
        let mut library = app.world_mut().resource_mut::<WidgetLibrary>();
        library.insert(rec, Widget::from_ron(r#"(root: (kind: Text((text: "REC"))))"#).unwrap());
        library.insert(clock, Widget::from_ron(r#"(root: (kind: Text((text: "03:14"))))"#).unwrap());
        app.world_mut().resource_mut::<Ps2Environment>().screen_widgets = vec![rec.into(), clock.into()];
        app.update();
        assert!(shown(&mut app).is_empty(), "no player view yet");

        let camera = player_view(&mut app);
        app.update();
        app.update();
        assert_eq!(shown(&mut app), [(0, rec.into(), camera), (1, clock.into(), camera)]);
        let mut roots = app.world_mut().query::<(&ScreenWidget, &WidgetRoot)>();
        assert!(roots.iter(app.world()).all(|(_, root)| root.height == 448), "drawn at the view's size");

        // Changing the list in World Settings while playing.
        app.world_mut().resource_mut::<Ps2Environment>().screen_widgets = vec![clock.into()];
        app.update();
        assert_eq!(shown(&mut app), [(0, clock.into(), camera)]);

        // Stopping play takes them away.
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Editing);
        app.update();
        assert!(shown(&mut app).is_empty());
    }
}
