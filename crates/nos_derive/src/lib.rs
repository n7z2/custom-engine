//! `#[derive(ClassFields)]` for the engine's Rust actor classes (used through
//! `nos_engine::prelude`). It tells the engine what the struct's own code says
//! about each field, as Unreal's header tool reads a `UPROPERTY` from a C++
//! header:
//!
//! - its name, as the level saves it (serde's `rename` followed; `skip` and
//!   `skip_serializing` fields left out);
//! - its `///` comment, the field's tooltip in Details unless the class's
//!   `fields` gives one;
//! - its type, through the engine's `FieldValue` trait: a number, a whole
//!   number, a bool, a text, an `ObjectRef<T>` or `DataRef<T>` (with `T`'s name) or a `Vec` of
//!   one of those (its elements' kind, known even when it's empty). A type the
//!   engine can't describe (your own struct, a `Vec3`) is shown as before, from
//!   its default's value ("set in code" in Details). So is a field saved by its
//!   own functions (serde's `with`, `serialize_with`, `deserialize_with`), and
//!   every field of a struct saved in another shape (`transparent`, `into`,
//!   `from`, `try_from`): what's saved isn't its type's shape.
//!
//! ```ignore
//! #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
//! #[serde(default)]
//! struct Siren {
//!     /// Seconds between wails.
//!     delays: Vec<f32>,
//! }
//! ```

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{meta::ParseNestedMeta, parse_macro_input, Data, DeriveInput, Fields, LitStr, Token};

/// Implements `ClassFields` for an actor class's struct: each field's saved
/// name, its `///` comment and its type. Every `Actor` and `GameData` needs it.
#[proc_macro_derive(ClassFields)]
pub fn derive_class_fields(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match class_fields(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn class_fields(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    // Saved in another shape than its fields' (serde's `transparent`, `into`,
    // `from`, `try_from`): none of them described.
    let mut reshaped = false;
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename_all") || meta.path.is_ident("rename_all_fields") {
                return Err(meta.error(
                    "ClassFields doesn't follow serde's `rename_all`: rename each field with #[serde(rename = \"...\")]",
                ));
            }
            if ["transparent", "into", "from", "try_from"].iter().any(|k| meta.path.is_ident(k)) {
                reshaped = true;
            }
            ignore(meta)
        })?;
    }
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => fields.named.iter().collect(),
            Fields::Unit => Vec::new(),
            Fields::Unnamed(_) => {
                return Err(syn::Error::new_spanned(
                    name,
                    "ClassFields: an actor class or a kind of data is a struct with named fields (its fields are saved by name)",
                ))
            }
        },
        _ => return Err(syn::Error::new_spanned(name, "ClassFields: an actor class or a kind of data is a struct with named fields")),
    };
    let mut entries = Vec::new();
    for field in fields {
        let Some(ident) = &field.ident else { continue };
        let mut saved = ident.to_string();
        // A raw name (`r#type`) is saved without its `r#`.
        if let Some(raw) = saved.strip_prefix("r#") {
            saved = raw.to_owned();
        }
        let mut skipped = false;
        // Saved by its own functions (`with`, `serialize_with`,
        // `deserialize_with`): not in its type's shape, so not described.
        let mut custom = reshaped;
        for attr in field.attrs.iter().filter(|a| a.path().is_ident("serde")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("skip") || meta.path.is_ident("skip_serializing") {
                    skipped = true;
                    Ok(())
                } else if meta.path.is_ident("flatten") {
                    Err(meta.error("ClassFields can't describe a flattened field: Details shows a class's own fields"))
                } else if meta.path.is_ident("rename") {
                    if meta.input.peek(Token![=]) {
                        saved = meta.value()?.parse::<LitStr>()?.value();
                        Ok(())
                    } else {
                        meta.parse_nested_meta(|inner| {
                            let value = inner.value()?.parse::<LitStr>()?.value();
                            if inner.path.is_ident("serialize") {
                                saved = value;
                            }
                            Ok(())
                        })
                    }
                } else {
                    if ["with", "serialize_with", "deserialize_with"].iter().any(|k| meta.path.is_ident(k)) {
                        custom = true;
                    }
                    ignore(meta)
                }
            })?;
        }
        if skipped {
            continue;
        }
        let doc = LitStr::new(&doc_text(&field.attrs), Span::call_site());
        let saved = LitStr::new(&saved, Span::call_site());
        let ty = &field.ty;
        let value = if custom {
            quote! { ::std::option::Option::None }
        } else {
            quote! { (&::nos_engine::actor::class_fields::Probe::<#ty>::new()).field_type() }
        };
        entries.push(quote! {
            ::nos_engine::actor::ClassField {
                name: #saved,
                doc: #doc,
                value: #value,
            }
        });
    }
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::nos_engine::actor::ClassFields for #name #ty_generics #where_clause {
            fn class_fields() -> ::std::vec::Vec<::nos_engine::actor::ClassField> {
                // A type `FieldValue` describes gives its kind; any other, none.
                #[allow(unused_imports)]
                use ::nos_engine::actor::class_fields::{Described as _, NotDescribed as _};
                ::std::vec![#(#entries),*]
            }
        }
    })
}

/// Past a serde setting this derive doesn't need (`default`, `with = "..."`,
/// `bound(...)`).
fn ignore(meta: ParseNestedMeta) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<syn::Expr>()?;
    } else if meta.input.peek(syn::token::Paren) {
        meta.parse_nested_meta(ignore)?;
    }
    Ok(())
}

/// A field's `///` lines as one tooltip: lines joined with spaces, an empty line
/// starting a new one (a line break), as the C++ header tool joins them.
fn doc_text(attrs: &[syn::Attribute]) -> String {
    let mut lines = Vec::new();
    for attr in attrs.iter().filter(|a| a.path().is_ident("doc")) {
        let syn::Meta::NameValue(value) = &attr.meta else { continue };
        let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }) = &value.value else { continue };
        // A `/** */` block comes as one, with its lines in it.
        for line in text.value().split('\n') {
            let line = line.trim();
            lines.push(line.strip_prefix('*').map_or(line, str::trim).to_owned());
        }
    }
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in lines {
        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(&line);
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(code: &str) -> Result<String, String> {
        let input: DeriveInput = syn::parse_str(code).unwrap();
        class_fields(&input).map(|tokens| tokens.to_string()).map_err(|e| e.to_string())
    }

    #[test]
    fn each_field_gives_its_saved_name_comment_and_type() {
        let out = expand(
            r#"
            #[serde(default)]
            struct Siren {
                /// Seconds between wails,
                /// in order.
                ///
                /// Then again.
                delays: Vec<f32>,
                #[serde(rename = "sound")]
                wail_sound: String,
                #[serde(skip)]
                playing: bool,
                #[serde(default, skip_serializing_if = "Option::is_none", rename(serialize = "out", deserialize = "in"))]
                r#type: Option<i32>,
                door: ObjectRef<Door>,
                #[serde(with = "as_text")]
                written: Vec<f32>,
                #[serde(deserialize_with = "by_name")]
                target: ObjectRef,
            }"#,
        )
        .unwrap();
        assert!(out.contains(r#"name : "delays" , doc : "Seconds between wails, in order.\nThen again." "#), "{out}");
        assert!(out.contains("Probe :: < Vec < f32 > >"), "{out}");
        assert!(out.contains(r#"name : "sound" , doc : """#), "renamed: {out}");
        assert!(!out.contains("playing"), "skipped: {out}");
        assert!(out.contains(r#"name : "out""#), "serialized as: {out}");
        assert!(out.contains("Probe :: < ObjectRef < Door > >"), "{out}");
        assert!(out.contains("impl :: nos_engine :: actor :: ClassFields for Siren"), "{out}");
        // Saved by its own functions: not its type's shape, so none.
        assert!(out.contains(r#"name : "written" , doc : "" , value : :: std :: option :: Option :: None"#), "{out}");
        assert!(out.contains(r#"name : "target" , doc : "" , value : :: std :: option :: Option :: None"#), "{out}");
        // A struct saved as something else: none of its fields described.
        let out = expand(r#"#[serde(from = "Raw", into = "Raw")] struct Wrapped { delays: Vec<f32> }"#).unwrap();
        assert!(out.contains(r#"name : "delays" , doc : "" , value : :: std :: option :: Option :: None"#), "{out}");
    }

    #[test]
    fn what_it_cant_describe_is_a_clear_error() {
        assert!(expand("struct Pair(f32, f32);").unwrap_err().contains("named fields"));
        assert!(expand("enum Mode { On }").unwrap_err().contains("named fields"));
        assert!(expand(r#"#[serde(rename_all = "camelCase")] struct A { a: f32 }"#).unwrap_err().contains("rename_all"));
        assert!(expand("struct A { #[serde(flatten)] inner: B }").unwrap_err().contains("flattened"));
        // No fields at all: none.
        assert!(expand("struct Empty;").unwrap().contains(":: std :: vec ! []"));
        // Generic classes keep their parameters.
        assert!(expand("struct Holder<T: Default> { item: T }").unwrap().contains("impl < T : Default > :: nos_engine :: actor :: ClassFields for Holder < T >"));
    }
}
