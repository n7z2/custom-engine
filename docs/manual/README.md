# Instruction manual

The reference for everything game code can call in the engine: the syntax of
each function, what it does, and an example. Like Unreal's C++ API reference,
for this engine.

New to the engine? Start with [CODING.md](../CODING.md) (how to write and
register a class), then come back here to look things up.

## Pages

| Page | What's in it | Unity | Unreal |
|---|---|---|---|
| [Actor](Actor.md) | A class of game object and its callbacks: `begin_play`, `tick`, `interact`, `on_event`… | `MonoBehaviour` | `AActor` |
| [ActorContext](ActorContext.md) | `ctx.`: every function an actor calls: time, input, objects, events, sound, sight | `this`, `GameObject`, `Time`, `Input` | `AActor` functions, `UGameplayStatics` |
| [Characters](Characters.md) | `Pawn`, `Character`, `PlayerController` and their settings | `CharacterController` | `APawn`, `ACharacter`, `APlayerController` |
| [Vhs](Vhs.md) | `VhsLook`: the taped look of a camcorder or security camera, with REC, date and clock | post-processing Volume + Canvas | post-process material + UMG widget |
| [Widget](Widget.md) | `Widget`, `ShownWidget`, `WidgetEvent`: your own interface from building blocks, in `.widget.ron` files, with buttons, sliders and text boxes | Canvas + UI elements | UMG Widget Blueprint |
| [C++](Cpp.md) | Writing classes in C++: `ps2::Actor`, `ps2::Context`, fields, and the C++ name of every function | C# scripts | C++ classes |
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
  name. Use `if let Some(door) = ctx.find("Door") { … }`.
- `Vec3`, `Transform`, `KeyCode` come from Bevy (`use bevy::prelude::*`).
  Engine types come from `use ps2_engine::prelude::*`.

## Coming later

Functions that are planned but not written yet (tags, timers, ray casts, camera
shake, saving…) are in [roadmap/GAME_CODE.md](../roadmap/GAME_CODE.md). They get
a page here the moment they exist.
