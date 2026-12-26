//! The module path each source file of a target is declared under (FR-006).
//!
//! `#[path]` puts a file at a module path its own location does not spell, so
//! the declarations are read from the target's root file downward, resolving
//! each file as `rustc` does. Macros are not expanded: a file declared by one
//! is absent here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use ix_trace_rs::implements;
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, ExprLit, Item, ItemMod, Lit, Meta, Token};

/// Bound recursion even when paths through symlinks keep changing.
const DEPTH: usize = 64;

/// The declared module paths of each file, the root file's being empty.
pub(crate) type Declared = BTreeMap<PathBuf, FileModules>;

#[derive(Default)]
pub(crate) struct FileModules {
    pub(crate) prefixes: BTreeSet<Vec<String>>,
    // Keep the syntax tree only for files with competing declarations.
    pub(crate) ambiguous_items: Option<Vec<Item>>,
}

#[derive(Default)]
struct Walk {
    declared: Declared,
    // Disabled cfg branches may form cycles. Keep sibling aliases independent.
    active: BTreeSet<PathBuf>,
}

/// Read the `mod` declarations reachable from `root_file`.
#[implements("FR-006-AC-25")]
pub(crate) fn declared(root_file: &Path) -> Declared {
    let mut found = Walk::default();
    let dir = root_file.parent().unwrap_or(Path::new("")).to_path_buf();
    read(&lexical(root_file), &dir, &[], &mut found);
    found.declared
}

/// `path` with its `.` and `..` components resolved by name alone.
#[implements("FR-006-AC-25")]
pub(crate) fn lexical(path: &Path) -> PathBuf {
    let mut out: Vec<Component<'_>> = Vec::new();
    for component in path.components() {
        match (component, out.last()) {
            (Component::CurDir, _) => {}
            (Component::ParentDir, Some(Component::Normal(_))) => {
                out.pop();
            }
            // The parent of a root is the root.
            (Component::ParentDir, Some(Component::RootDir)) => {}
            _ => out.push(component),
        }
    }
    out.iter().collect()
}

/// Record `file` under `prefix` and follow its declarations. `child_dir` is
/// where its undecorated `mod name;` declarations are looked up.
#[implements("FR-006-AC-25")]
fn read(file: &Path, child_dir: &Path, prefix: &[String], found: &mut Walk) {
    if prefix.len() > DEPTH || found.active.contains(file) {
        return;
    }
    let Ok(source) = std::fs::read_to_string(file) else {
        return;
    };
    let entry = found.declared.entry(file.to_path_buf()).or_default();
    if !entry.prefixes.insert(prefix.to_vec()) {
        return;
    }
    let ambiguous = entry.prefixes.len() > 1;
    let Ok(parsed) = syn::parse_file(&source) else {
        return;
    };
    let path_dir = file.parent().unwrap_or(Path::new(""));
    found.active.insert(file.to_path_buf());
    items(&parsed.items, path_dir, child_dir, prefix, found);
    found.active.remove(file);
    if ambiguous {
        found
            .declared
            .entry(file.to_path_buf())
            .or_default()
            .ambiguous_items = Some(parsed.items);
    }
}

/// Follow the modules of `items`. A `#[path]` among them is relative to
/// `path_dir`, any other file to `child_dir`.
#[implements("FR-006-AC-25")]
fn items(list: &[Item], path_dir: &Path, child_dir: &Path, prefix: &[String], found: &mut Walk) {
    for item in list {
        let Item::Mod(module) = item else { continue };
        module_item(module, path_dir, child_dir, prefix, found);
    }
}

#[implements("FR-006-AC-25")]
fn module_item(
    module: &ItemMod,
    path_dir: &Path,
    child_dir: &Path,
    prefix: &[String],
    found: &mut Walk,
) {
    let name = module.ident.unraw().to_string();
    let mut prefix = prefix.to_vec();
    prefix.push(name.clone());
    let paths = path_attributes(&module.attrs);
    // Without a plain `#[path]` the conventional location is a candidate too: a
    // `cfg_attr` path applies only under its condition.
    let plain_path = module.attrs.iter().any(|a| a.path().is_ident("path"));

    if let Some((_, inner)) = &module.content {
        // `#[path]` on an inline module names the directory of its children.
        let mut dirs: Vec<PathBuf> = paths.iter().map(|p| path_dir.join(p)).collect();
        if !plain_path {
            dirs.push(child_dir.join(&name));
        }
        for dir in dirs {
            items(inner, &dir, &dir, &prefix, found);
        }
        return;
    }

    // A file named by `#[path]` looks its children up beside itself.
    for path in &paths {
        let file = lexical(&path_dir.join(path));
        let dir = file.parent().unwrap_or(Path::new("")).to_path_buf();
        read(&file, &dir, &prefix, found);
    }
    if !plain_path {
        let dir = child_dir.join(&name);
        read(
            &lexical(&child_dir.join(format!("{name}.rs"))),
            &dir,
            &prefix,
            found,
        );
        read(&lexical(&dir.join("mod.rs")), &dir, &prefix, found);
    }
}

/// Every path the attributes give the module, `cfg_attr` ones included.
#[implements("FR-006-AC-25")]
fn path_attributes(attributes: &[Attribute]) -> Vec<String> {
    let mut paths = Vec::new();
    for attribute in attributes {
        collect_paths(&attribute.meta, &mut paths);
    }
    paths
}

#[implements("FR-006-AC-25")]
fn collect_paths(meta: &Meta, paths: &mut Vec<String>) {
    if let Meta::List(list) = meta {
        if list.path.is_ident("cfg_attr") {
            let inner = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
            for attr in inner.iter().flatten().skip(1) {
                collect_paths(attr, paths);
            }
        }
    } else {
        paths.extend(path_value(meta));
    }
}

/// A disabled alias can share the start of a real test name. Prefer a
/// remainder that the file actually declares, including inline modules.
#[implements("FR-006-AC-25")]
pub(crate) fn defines(items: &[Item], symbol: &str) -> bool {
    match symbol.split_once("::") {
        Some((head, rest)) => items.iter().any(|item| {
            matches!(item, Item::Mod(m) if m.ident.unraw() == head
                && m.content.as_ref().is_some_and(|(_, inner)| defines(inner, rest)))
        }),
        None => items
            .iter()
            .any(|item| matches!(item, Item::Fn(f) if f.sig.ident.unraw() == symbol)),
    }
}

/// The string of a `path = "…"` attribute.
#[implements("FR-006-AC-25")]
fn path_value(meta: &Meta) -> Option<String> {
    let Meta::NameValue(pair) = meta else {
        return None;
    };
    if !pair.path.is_ident("path") {
        return None;
    }
    match &pair.value {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Some(text.value()),
        _ => None,
    }
}
