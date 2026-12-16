# Instruction manual

The reference for everything game code can call in the engine: the syntax of
each function, what it does, and an example. Like Unreal's C++ API reference,
for this engine.

New to the engine? Start with [CODING.md](../CODING.md) (how to write and
register a class), then come back here to look things up.

## Pages

| Page | What's in it | Unity | Unreal |
|---|---|---|---|
| [Actor](Actor.md) | A class of game object and its events: `on_begin`, `on_tick`, `on_event`, `on_end`, `on_move_done`, `on_overlap_begin`, `on_overlap_end`; its fields (arrays, objects), `#[derive(ClassFields)]` (their kinds, `///` comments as tooltips) and their settings in Details (`fields`: tooltip, display name, units, limits, edit condition, asset kind) | `MonoBehaviour`, `[SerializeField]`, `[Tooltip]`, `[Range]` | `AActor`, `UPROPERTY` and its `meta`, UnrealHeaderTool |
| [ActorContext](ActorContext.md) | every function an actor calls, grouped by system: `input`, `world`, `transform`, `tags`, `sound`, `physics`, `motion`, `nav`, `movement`, `sight`, `rendering`, `timers`, `settings`… | `this`, `GameObject`, `Time`, `Input` | `AActor` functions, `UWorld`, `UGameplayStatics` |
| [Characters](Characters.md) | `Pawn`, `Character`, `PlayerController` and their settings | `CharacterController` | `APawn`, `ACharacter`, `APlayerController` |
| [Vhs](Vhs.md) | `VhsLook`: the taped look of a camcorder or security camera, with REC, date and clock | post-processing Volume + Canvas | post-process material + UMG widget |
| [Widget](Widget.md) | Widgets made from code with [`widgets`](ActorContext.md#widgets): where they go and their units, the Panel placed in the level, pressing its buttons; `ShownWidget`, `WidgetEvent` for Rust tools | UI Toolkit from a script | UMG widgets built in C++, Widget Component |
| [C++](Cpp.md) | Writing classes in C++: `nos::Actor`, `nos::Pawn`, `nos::Character`, their grouped members, fields, tooltips from the `///` comments (the engine's header tool, `nos_header_tool`), and the old names | C# scripts | C++ classes, UnrealHeaderTool |
| [Sound](Sound.md) | `SoundSource`, `SoundPlace`: playing sounds with your own settings | `AudioSource` | `UGameplayStatics::PlaySoundAtLocation` |

## How a page reads

Each function has:

- **Syntax**: how it's written in Rust.
- What it does, and what it gives back.
- **Example**: a few lines that work as they are, inside an actor.
- **Unity / Unreal**: the closest thing there, if you know those engines.

## Things to know about Rust here

- `Entity` is a handle to any object, like a `GameObject` reference or an
  `AActor*`. It's cheap to copy and store in a field.
- `Option<T>` means "maybe nothing": `find` gives `None` if no object has that
  name. Use `if let Some(door) = ctx.world().find("Door") { … }`.
- `Vec3`, `Transform`, `KeyCode` come from Bevy (`use bevy::prelude::*`).
  Engine types come from `use nos_engine::prelude::*`.

## Coming later

Functions that are planned but not written yet (sequences, time scale, camera
shake, saving…) are in [roadmap/GAME_CODE.md](../roadmap/GAME_CODE.md). They get
a page here the moment they exist.
