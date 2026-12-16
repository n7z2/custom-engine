//! Rule 15: the editor's own look is in one place, `src/theme.rs`. No other
//! file of the editor writes a colour itself: as numbers (egui's `Color32`, a
//! hex code, Bevy's `Color::srgb`...), or as one of egui's or Bevy's named
//! colours, so the charcoal-and-amber theme can't be undone by a panel with
//! Unreal's blue or a grey of its own. Black, white and see-through are fine, and
//! so are colours worked out from a value (a picked colour, a picture's pixels).

use std::path::Path;

/// egui's named colours that may be used anywhere.
const ALLOWED: [&str; 3] = ["WHITE", "BLACK", "TRANSPARENT"];

/// Making a colour from numbers: one written with a number literal is the
/// file's own colour (black or white with some see-through is fine).
const FROM_NUMBERS: [&str; 14] = [
    "from_rgb(", "from_rgba_unmultiplied(", "from_rgba_premultiplied(", "from_gray(", "Color::srgb(", "Color::srgba(", "Color::srgb_u8(", "Color::srgba_u8(",
    "Color::linear_rgb(", "Color::linear_rgba(", "Color::hsl(", "Color::hsla(", "Srgba::new(", "LinearRgba::new(",
];

/// Ways of writing a colour that are always the file's own.
const ALWAYS: [&str; 4] = ["from_hex(", "hex_color!", "Srgba::hex(", "palettes::"];

/// Whether `code` names one of egui's colours (`Color32::GOLD`) other than the allowed ones.
fn names_a_colour(code: &str) -> bool {
    code.match_indices("Color32::").any(|(at, m)| {
        let name: String = code[at + m.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let constant = !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        constant && !ALLOWED.contains(&name.as_str())
    })
}

/// The lines of `source` (outside its tests) that write a colour themselves.
fn own_colours(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let tests_follow = lines.get(i + 1).is_some_and(|next| next.trim_start().starts_with("mod "));
        if line.trim_start() == "#[cfg(test)]" && tests_follow {
            break;
        }
        let code = line.split("//").next().unwrap_or("");
        let numbers = FROM_NUMBERS
            .iter()
            .any(|f| code.split(f).skip(1).any(|after| after.trim_start().starts_with(|c: char| c.is_ascii_digit())));
        let always = ALWAYS.iter().any(|w| code.contains(w));
        if numbers || always || names_a_colour(code) {
            found.push((i + 1, line.trim().to_owned()));
        }
    }
    found
}

#[test]
fn colours_are_only_in_the_theme() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name == "theme.rs" {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        found.extend(own_colours(&source).into_iter().map(|(line, text)| format!("{name}:{line}: {text}")));
    }
    assert!(found.is_empty(), "colours outside theme.rs:\n{}", found.join("\n"));
}

#[test]
fn the_check_finds_numbers_and_named_colours_but_not_worked_out_colours() {
    let source = "let a = egui::Color32::from_rgb(56, 132, 255);\n\
                  let b = Color32::from_gray( 26);\n\
                  let c = egui::Color32::LIGHT_GRAY;\n\
                  let d = egui::Color32::from_rgb(r, g, b);\n\
                  let e = egui::Color32::WHITE; // Color32::GRAY in a comment\n\
                  let f = Color32::GOLD;\n\
                  let g = egui::Color32::from_hex(\"#ff8000\");\n\
                  let h = Color::srgb(0.145, 0.15, 0.18);\n\
                  let i = Color::srgba(value[0], value[1], value[2], 1.0);\n\
                  let j = Color32::DEBUG_COLOR;\n\
                  let k = egui::Color32::TRANSPARENT.gamma_multiply(0.5);\n\
                  let l = Color::srgba_u8(c.r(), c.g(), c.b(), c.a());\n\
                  let m = bevy::color::palettes::css::RED;\n\
                  let n = egui::Color32::from_black_alpha(170);\n\
                  #[cfg(test)]\n\
                  mod tests {\n\
                  let z = Color32::from_rgb(1, 2, 3);";
    let lines: Vec<usize> = own_colours(source).into_iter().map(|(line, _)| line).collect();
    assert_eq!(lines, [1, 2, 3, 6, 7, 8, 10, 13]);
}
