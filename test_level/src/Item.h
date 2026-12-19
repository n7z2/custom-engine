#pragma once
#include <nos/actor.hpp>

/// What something the player can carry is: one file per thing in assets/Items/,
/// for the inventory and looking at one (roadmap item 35).
struct Item : nos::GameData {
    /// As the player reads it.
    std::string name;
    /// Shown for it where there's no room for the thing itself.
    std::string picture;
    /// The thing itself, to turn around and look at.
    std::string model;

    static void fields(nos::Fields<Item>& f) {
        f.add("name", &Item::name);
        f.add("picture", &Item::picture).asset(nos::AssetKind::Texture);
        f.add("model", &Item::model).asset(nos::AssetKind::Model);
    }
};
