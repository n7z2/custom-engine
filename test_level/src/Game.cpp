// The Apartment's classes. Each one listed here shows up in the editor, under
// Details > Actor class.
#include "Camcorder.h"
#include "CctvOverlay.h"
#include "Door.h"
#include "EventZone.h"
#include "Flashlight.h"
#include "Hands.h"
#include "Keypad.h"
#include "Notice.h"
#include "PlayerCharacter.h"
#include "RoomSwitch.h"
#include "ScreenOptions.h"
#include "Stalker.h"
// The /// comments above their fields, read by the engine's header tool when
// building (build.rs): the fields' tooltips in Details.
#include "ps2_field_comments.h"

PS2_GAME_CLASSES(
    PS2_CLASS(Camcorder),
    PS2_CLASS(CctvOverlay),
    PS2_CLASS(Door),
    PS2_CLASS(EventZone),
    PS2_CLASS(Flashlight),
    PS2_CLASS(Hands),
    PS2_CLASS(Keypad),
    PS2_CLASS(Notice),
    PS2_CLASS(PlayerCharacter),
    PS2_CLASS(RoomSwitch),
    PS2_CLASS(ScreenOptions),
    PS2_CLASS(Stalker)
)
