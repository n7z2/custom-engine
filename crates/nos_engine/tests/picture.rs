//! A view's picture drawn for real ([`drawing`]): what the other tests only work
//! out or ask for.

mod drawing;

use bevy::prelude::*;
use drawing::{color_at, Drawing};
use nos_engine::{
    prelude::*,
    project::ProjectSettings,
    render::{lighting::LightingMethodOverride, picture::tone_map},
    settings::UserSettings,
};

/// No light, no fog, no colour levels, no effects.
fn dark() -> NosEnvironment {
    NosEnvironment {
        ambient_intensity: 0.0,
        sun_intensity: 0.0,
        fog_enabled: false,
        color_levels: 0.0,
        picture: PictureSettings { bloom: Some(0.0), ambient_occlusion: Some(0.0), ..default() },
        ..default()
    }
}

/// A surface whose pipeline for the picture isn't ready yet, but is for the
/// depth ambient occlusion looks at: it's only missing, not a hole through
/// what's behind it. Here it's never ready, as its shader waits for a file
/// that doesn't come.
#[test]
fn a_surface_not_ready_yet_is_no_hole() {
    let mut view = Drawing::new(dark());
    view.look(|p| p.ambient_occlusion = None);
    // Behind, drawn by another shader.
    let world = view.app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(20.0, 20.0, 0.1));
    let green = StandardMaterial { base_color: Color::linear_rgb(0.0, 0.5, 0.0), unlit: true, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(green);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), KeepStandardMaterial, Transform::from_xyz(0.0, 0.0, -8.0)));
    let red = NosMaterial { base_color: Color::linear_rgb(0.5, 0.0, 0.0), unlit: true, ..default() };
    view.solid(Vec3::splat(1.0), Vec3::new(0.0, 0.0, -3.0), red);
    let seen = |view: &mut Drawing| {
        let image = view.draw();
        (color_at(&image, 0.5, 0.5), color_at(&image, 0.1, 0.5))
    };
    let close = |color: Vec3, wanted: Vec3| (color - wanted).length() < 0.02;
    let (red, green) = (Vec3::X * 0.5, Vec3::Y * 0.5);
    let (middle, side) = seen(&mut view);
    assert!(close(middle, red) && close(side, green), "both there: {middle}, {side}");

    let shader = view.app.world().resource::<AssetServer>().load::<Shader>("embedded://nos_engine/render/nos_vertex_lit.wgsl");
    let change = |view: &mut Drawing, extra: &str| {
        let mut shaders = view.app.world_mut().resource_mut::<Assets<Shader>>();
        let source = include_str!("../src/render/nos_vertex_lit.wgsl");
        shaders.insert(&shader, Shader::from_wgsl(format!("{source}{extra}"), "embedded://nos_engine/render/nos_vertex_lit.wgsl"));
    };
    // Also when the view's own settings change, which needs new pipelines: not in
    // 16-bit colour without tone mapping and bloom, in it with them or with fog.
    for (name, toned, fog) in [("as it was", true, None), ("not toned", false, None), ("with fog", false, Some(1e-4)), ("as it was again", true, None)] {
        view.look(|p| p.volumetric_fog = fog);
        let mut settings = UserSettings::for_editor(&ProjectSettings::default());
        settings.choose(|s| (s.tone_mapping, s.bloom_quality) = (toned, if toned { EffectQuality::Medium } else { EffectQuality::Off }));
        settings.apply();
        view.app.insert_resource(settings);
        change(&mut view, "\n#import \"never_there.wgsl\"::nothing\nfn waits() -> f32 { return nothing(); }\n");
        let (middle, side) = seen(&mut view);
        assert_eq!(view.app.world().get::<Camera>(view.camera).unwrap().hdr, toned || fog.is_some());
        assert!(close(middle, green) && close(side, green), "{name}: what's behind it, not a hole: {middle}, {side}");
        // Ready: it's there, nothing is left out for good.
        change(&mut view, "");
        let (middle, side) = seen(&mut view);
        assert!(close(middle, red) && close(side, green), "{name}: both there: {middle}, {side}");
    }
}

/// The shader works the tone curve out as [`tone_map`] says.
#[test]
fn glowing_things_are_toned_as_worked_out_and_bloom() {
    let mut view = Drawing::new(dark());
    let colour = Vec3::new(0.9, 0.1, 0.4);
    let glowing = |glow_brightness| NosMaterial {
        base_color: Color::linear_rgb(colour.x, colour.y, colour.z),
        unlit: true,
        glow_brightness,
        ..default()
    };
    let mut tube = view.solid(Vec3::new(1.0, 1.0, 0.1), Vec3::new(0.0, 0.0, -4.0), glowing(1.0));
    let mut look = |view: &mut Drawing, glow_brightness: f32| {
        view.app.world_mut().despawn(tube);
        tube = view.solid(Vec3::new(1.0, 1.0, 0.1), Vec3::new(0.0, 0.0, -4.0), glowing(glow_brightness));
        let image = view.draw();
        // On it, and beside it.
        (color_at(&image, 0.5, 0.5), color_at(&image, 0.7, 0.5))
    };
    for brightness in [0.5, 1.0, 2.0, 6.0, 40.0] {
        let (on, beside) = look(&mut view, brightness);
        let wanted = tone_map(colour * brightness, &Picture::default());
        assert!((on - wanted).abs().max_element() < 0.012, "{brightness}: {on}, worked out {wanted}");
        assert_eq!(beside, Vec3::ZERO, "no bloom yet");
    }
    view.look(|p| p.bloom = None);
    let (_, none) = look(&mut view, 0.5);
    let (_, some) = look(&mut view, 6.0);
    assert!(none.x < 0.002 && some.x > 0.008 && some.x > some.y * 2.0, "only what's bright, in its colour: {none}, {some}");

    // Lit per vertex as bright as its colour, whatever it's set to.
    view.app.insert_resource(LightingMethodOverride(Some(LightingMethod::PerVertex)));
    let (on, beside) = look(&mut view, 6.0);
    assert!((on - colour).abs().max_element() < 0.012 && beside == Vec3::ZERO, "{on}, {beside}");
}

/// A light that fades evenly lights a wall right in front of it as it does lit
/// per vertex; one that doesn't, many times more.
#[test]
fn a_light_that_fades_evenly_does_not_glare_close_by() {
    let mut view = Drawing::new(dark());
    view.look(|p| p.shoulder = Some(0.0));
    let (intensity, range) = (0.2, 14.0);
    let light = NosSpotLight { color: Color::WHITE, intensity, range, angle: 30.0, shadows: false, ..default() };
    let lamp = view.app.world_mut().spawn((light, Transform::default())).id();
    let mut wall = None;
    let mut lit = |view: &mut Drawing, away: f32, evenly: bool| {
        if let Some(wall) = wall.take() {
            view.app.world_mut().despawn(wall);
        }
        wall = Some(view.solid(Vec3::new(40.0, 40.0, 0.1), Vec3::new(0.0, 0.0, -away - 0.05), default()));
        view.app.world_mut().get_mut::<NosSpotLight>(lamp).unwrap().fades_evenly = evenly;
        color_at(&view.draw(), 0.5, 0.5).x
    };
    for away in [0.5, 1.0, 4.67, 9.0] {
        let ours = intensity * (1.0 - away / range).powi(2);
        let value = lit(&mut view, away, true);
        assert!((value - ours).abs() < ours * 0.15 + 0.004, "{away} m: {value}, per vertex {ours}");
    }
    assert!(lit(&mut view, 1.0, false) > lit(&mut view, 1.0, true) * 4.0);
    let (real, even) = (lit(&mut view, 4.67, false), lit(&mut view, 4.67, true));
    assert!((real - even).abs() < even * 0.1, "a third of the way out they're alike: {real}, {even}");
}

/// Lit per pixel, a light that fades evenly follows its Fade curve as it does
/// lit per vertex; one that doesn't fade evenly has none.
#[test]
fn a_light_fades_along_its_curve_in_both_lighting_methods() {
    let mut view = Drawing::new(dark());
    view.look(|p| p.shoulder = Some(0.0));
    let (intensity, range) = (0.4, 12.0);
    let light = NosSpotLight { color: Color::WHITE, intensity, range, angle: 40.0, shadows: false, fades_evenly: true, ..default() };
    let lamp = view.app.world_mut().spawn((light, Transform::default())).id();
    for away in [1.0, 4.0, 8.0] {
        let wall = view.solid(Vec3::new(40.0, 40.0, 0.1), Vec3::new(0.0, 0.0, -away - 0.05), default());
        for curve in [0.5, 1.0, 2.0, 5.0] {
            view.app.world_mut().get_mut::<NosSpotLight>(lamp).unwrap().fade_curve = curve;
            let wanted = intensity * (1.0 - away / range).powf(curve);
            for method in [LightingMethod::PerVertex, LightingMethod::PerPixel] {
                view.app.insert_resource(LightingMethodOverride(Some(method)));
                let value = color_at(&view.draw(), 0.5, 0.5).x;
                assert!((value - wanted).abs() < wanted * 0.15 + 0.004, "{method:?}, {curve} at {away} m: {value}, worked out {wanted}");
            }
        }
        view.app.world_mut().despawn(wall);
    }
    view.solid(Vec3::new(40.0, 40.0, 0.1), Vec3::new(0.0, 0.0, -4.05), default());
    let mut real = |curve: f32| {
        let mut light = view.app.world_mut().get_mut::<NosSpotLight>(lamp).unwrap();
        (light.fades_evenly, light.fade_curve) = (false, curve);
        color_at(&view.draw(), 0.5, 0.5).x
    };
    assert_eq!(real(2.0), real(8.0), "as a real lamp's, whatever its curve");
}

/// A light's Shine scales its shiny spot and nothing else.
#[test]
fn a_lights_shine_is_its_shiny_spot() {
    let mut view = Drawing::new(dark());
    view.look(|p| p.shoulder = Some(0.0));
    // Its spot in the middle of a glossy wall; a tube's, of each of its parts.
    let glossy = NosMaterial { base_color: Color::linear_rgb(0.1, 0.0, 0.0), roughness: 0.4, ..default() };
    view.solid(Vec3::new(40.0, 40.0, 0.1), Vec3::new(0.0, 0.0, -3.05), glossy);
    let light = NosPointLight { color: Color::WHITE, intensity: 0.4, range: 9.0, shadows: false, bounce: 0.0, ..default() };
    let lamp = view.app.world_mut().spawn((light, Transform::default())).id();
    for length in [0.0, 1.0] {
        let mut lit = |shine: f32| {
            let mut light = view.app.world_mut().get_mut::<NosPointLight>(lamp).unwrap();
            (light.length, light.shine) = (length, shine);
            color_at(&view.draw(), 0.5, 0.5)
        };
        let (none, usual, twice) = (lit(0.0), lit(1.0), lit(2.0));
        // Only the spot is green: the wall itself is red.
        assert!(none.y < 0.001 && none.x > 0.002, "{length} m: the wall lit, without a spot: {none}");
        assert!(usual.y > 0.02 && (twice.y / usual.y - 2.0).abs() < 0.15, "{length} m: {usual}, {twice}");
        assert!((twice.x - usual.x - (usual.x - none.x)).abs() < 0.01, "{length} m: {none}, {usual}, {twice}");
        assert_eq!(lit(1.0), usual, "as it was");
    }
    // A spot light's the same: straight on, as bright as the point light's.
    view.app.world_mut().despawn(lamp);
    let light = NosSpotLight { color: Color::WHITE, intensity: 0.4, range: 9.0, shadows: false, ..default() };
    let lamp = view.app.world_mut().spawn((light, Transform::default())).id();
    let mut lit = |shine: f32| {
        view.app.world_mut().get_mut::<NosSpotLight>(lamp).unwrap().shine = shine;
        let picture = view.draw();
        (color_at(&picture, 0.5, 0.5), color_at(&picture, 0.02, 0.5))
    };
    let ((none, _), (usual, beside), (twice, _)) = (lit(0.0), lit(1.0), lit(2.0));
    assert!(none.y < 0.001 && none.x > 0.002, "the wall lit, without a spot: {none}");
    assert!(usual.y > 0.02 && (twice.y / usual.y - 2.0).abs() < 0.15, "{usual}, {twice}");
    assert!(beside.max_element() < 0.001, "outside its cone: {beside}");
}

/// A point light's Bounce scales what comes back from the room: all a wall gets
/// that faces away from it.
#[test]
fn a_lights_bounce_is_what_comes_back_per_pixel() {
    let mut view = Drawing::new(dark());
    view.look(|p| p.shoulder = Some(0.0));
    view.solid(Vec3::new(40.0, 40.0, 0.1), Vec3::new(0.0, 0.0, -3.0), default());
    let light = NosPointLight { color: Color::WHITE, intensity: 1.0, range: 8.0, shadows: false, ..default() };
    let lamp = view.app.world_mut().spawn((light, Transform::from_xyz(0.0, 0.0, -5.0))).id();
    for length in [0.0, 1.0] {
        let mut lit = |bounce: f32| {
            let mut light = view.app.world_mut().get_mut::<NosPointLight>(lamp).unwrap();
            (light.length, light.bounce) = (length, bounce);
            color_at(&view.draw(), 0.5, 0.5).x
        };
        let (none, usual, threefold) = (lit(0.0), lit(1.0), lit(3.0));
        assert!(none < 0.001 && usual > 0.05, "{length} m: {none}, {usual}");
        assert!((threefold / usual - 3.0).abs() < 0.15, "{length} m: {threefold} of {usual}");
    }
}
