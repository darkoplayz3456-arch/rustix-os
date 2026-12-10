//! Phrase 13/20: "Files make an operating system a home."
//!
//! An in-memory virtual filesystem: a tree of directories and files held
//! in a BTreeMap on the kernel heap. It lives while the power holds, and
//! it gives the shell somewhere to be: paths, directories, listing.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

/// One node in the filesystem tree.
pub enum Node {
    Dir(BTreeMap<String, Node>),
    File(String),
}

impl Node {
    /// New empty directory.
    pub fn dir() -> Self {
        Node::Dir(BTreeMap::new())
    }
}

/// The filesystem root. Empty until `mkdir`/`touch` populate it.
static ROOT: Mutex<Node> = Mutex::new(Node::Dir(BTreeMap::new()));

/// What kind of node sits at a path (for `cd` and `ls` decisions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
}

/// Resolves `path` relative to `cwd` into a normalized component list.
/// Supports absolute paths (`/a/b`), `.`, and `..`.
pub fn resolve(cwd: &[String], path: &str) -> Vec<String> {
    let mut comps: Vec<String> = if path.starts_with('/') {
        Vec::new()
    } else {
        cwd.to_vec()
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                comps.pop();
            }
            name => comps.push(String::from(name)),
        }
    }
    comps
}

/// Renders a component list as a display path.
pub fn display(comps: &[String]) -> String {
    let mut s = String::from("/");
    for (i, c) in comps.iter().enumerate() {
        s.push_str(c);
        if i + 1 < comps.len() {
            s.push('/');
        }
    }
    s
}

/// Walks to the directory map at `comps` (mutable, for create/remove).
fn dir_at_mut<'a>(node: &'a mut Node, comps: &[String]) -> Option<&'a mut BTreeMap<String, Node>> {
    match comps.split_first() {
        None => match node {
            Node::Dir(map) => Some(map),
            Node::File(_) => None,
        },
        Some((first, rest)) => match node {
            Node::Dir(map) => dir_at_mut(map.get_mut(first)?, rest),
            Node::File(_) => None,
        },
    }
}

/// Walks to the node at `comps` (read-only, for cd/ls/cat).
fn node_at<'a>(node: &'a Node, comps: &[String]) -> Option<&'a Node> {
    match comps.split_first() {
        None => Some(node),
        Some((first, rest)) => match node {
            Node::Dir(map) => node_at(map.get(first)?, rest),
            Node::File(_) => None,
        },
    }
}

/// The kind of node at `comps`, if it exists.
pub fn kind_at(comps: &[String]) -> Option<Kind> {
    let root = ROOT.lock();
    node_at(&root, comps).map(|n| match n {
        Node::Dir(_) => Kind::Dir,
        Node::File(_) => Kind::File,
    })
}

/// Creates a directory at `path` (parents must exist, name must be new).
pub fn mkdir(cwd: &[String], path: &str) -> Result<(), &'static str> {
    let comps = resolve(cwd, path);
    let (name, parents) = comps.split_last().ok_or("no path given")?;
    let mut root = ROOT.lock();
    let dir = dir_at_mut(&mut root, parents).ok_or("parent directory does not exist")?;
    if dir.contains_key(name) {
        return Err("already exists");
    }
    dir.insert(String::from(name), Node::dir());
    Ok(())
}

/// Creates an empty file at `path` (parents must exist, name must be new).
pub fn touch(cwd: &[String], path: &str) -> Result<(), &'static str> {
    let comps = resolve(cwd, path);
    let (name, parents) = comps.split_last().ok_or("no path given")?;
    let mut root = ROOT.lock();
    let dir = dir_at_mut(&mut root, parents).ok_or("parent directory does not exist")?;
    if dir.contains_key(name) {
        return Err("already exists");
    }
    dir.insert(String::from(name), Node::File(String::new()));
    Ok(())
}

/// Lists a directory (by absolute or cwd-relative path) into a Vec of
/// (name, is_dir) pairs, sorted by name (BTreeMap order).
pub fn ls(cwd: &[String], path: &str) -> Result<Vec<(String, bool)>, &'static str> {
    let comps = resolve(cwd, path);
    let root = ROOT.lock();
    match node_at(&root, &comps) {
        Some(Node::Dir(map)) => Ok(map
            .iter()
            .map(|(k, v)| (k.clone(), matches!(v, Node::Dir(_))))
            .collect()),
        Some(Node::File(_)) => Err("not a directory"),
        None => Err("no such file or directory"),
    }
}

/// Writes (or appends to) a file at `path`, creating it if absent.
/// Parents must exist. This is how `echo hi > file` stores data.
pub fn write_file(cwd: &[String], path: &str, content: &str, append: bool) -> Result<(), &'static str> {
    let comps = resolve(cwd, path);
    let (name, parents) = comps.split_last().ok_or("no path given")?;
    let mut root = ROOT.lock();
    let dir = dir_at_mut(&mut root, parents).ok_or("parent directory does not exist")?;
    match dir.get_mut(name) {
        Some(Node::File(text)) => {
            if append {
                text.push_str(content);
            } else {
                *text = String::from(content);
            }
            Ok(())
        }
        Some(Node::Dir(_)) => Err("is a directory"),
        None => {
            dir.insert(String::from(name), Node::File(String::from(content)));
            Ok(())
        }
    }
}

/// Reads a file's contents back.
pub fn read_file(cwd: &[String], path: &str) -> Result<String, &'static str> {
    let comps = resolve(cwd, path);
    let root = ROOT.lock();
    match node_at(&root, &comps) {
        Some(Node::File(text)) => Ok(text.clone()),
        Some(Node::Dir(_)) => Err("is a directory"),
        None => Err("no such file or directory"),
    }
}

/// Removes a file (or an empty directory) at `path`.
pub fn rm(cwd: &[String], path: &str) -> Result<(), &'static str> {
    let comps = resolve(cwd, path);
    let (name, parents) = comps.split_last().ok_or("cannot remove '/'")?;
    let mut root = ROOT.lock();
    let dir = dir_at_mut(&mut root, parents).ok_or("parent directory does not exist")?;
    match dir.get(name) {
        None => Err("no such file or directory"),
        Some(Node::File(_)) => {
            dir.remove(name);
            Ok(())
        }
        Some(Node::Dir(map)) => {
            if map.is_empty() {
                dir.remove(name);
                Ok(())
            } else {
                Err("directory not empty")
            }
        }
    }
}

#[test_case]
fn test_mkdir_ls_roundtrip() {
    // a fresh subtree; ls must reflect exactly what was created
    let cwd: Vec<String> = Vec::new();
    assert!(mkdir(&cwd, "/tmpdir").is_ok());
    assert!(mkdir(&["tmpdir".into()], "inner").is_ok());
    let entries = ls(&cwd, "/tmpdir").expect("ls /tmpdir");
    assert!(entries.contains(&(String::from("inner"), true)));
    assert_eq!(
        kind_at(&[String::from("tmpdir"), String::from("inner")]),
        Some(Kind::Dir)
    );
    assert!(mkdir(&cwd, "/tmpdir").is_err(), "mkdir must reject duplicates");
}

#[test_case]
fn test_write_read_rm_roundtrip() {
    let cwd: Vec<String> = Vec::new();
    assert!(mkdir(&cwd, "/notes").is_ok());
    // overwrite write
    assert!(write_file(&cwd, "/notes/todo.txt", "boot shell", false).is_ok());
    assert_eq!(
        read_file(&cwd, "/notes/todo.txt"),
        Ok(String::from("boot shell"))
    );
    // append write
    assert!(write_file(&cwd, "/notes/todo.txt", " heap", true).is_ok());
    assert_eq!(
        read_file(&cwd, "/notes/todo.txt"),
        Ok(String::from("boot shell heap"))
    );
    // write into a directory must fail; removing a non-empty dir must fail
    assert!(write_file(&cwd, "/notes", "x", false).is_err());
    assert!(rm(&cwd, "/notes").is_err());
    // remove file, then the now-empty directory
    assert!(rm(&cwd, "/notes/todo.txt").is_ok());
    assert!(rm(&cwd, "/notes").is_ok());
    assert_eq!(kind_at(&["notes".into()]), None);
}
