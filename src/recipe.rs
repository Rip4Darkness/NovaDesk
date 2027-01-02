//! What Windhawk reads from the top of a mod's source file before it adds the mod: which programs it is for, and the
//! settings it starts with.

use crate::looks::Setting;
use yaml_rust2::{Yaml, YamlLoader};

#[derive(Debug, Default, PartialEq)]
pub struct Recipe {
    pub id: String,
    pub version: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub architecture: Vec<String>,
    /// By name, as Windhawk stores them: "Group.Name" and "List[0]".
    pub settings: Vec<(String, Setting)>,
}

/// The lines between `// ==name==` and `// ==/name==`.
fn block<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let inside = source.split_once(&format!("// =={name}=="))?.1;
    Some(inside.split_once(&format!("// ==/{name}=="))?.0)
}

/// None if this isn't a mod that can be added safely: its id and version become file names.
pub fn read(source: &str) -> Option<Recipe> {
    let mut recipe = Recipe::default();
    for line in block(source, "WindhawkMod")?.lines() {
        let Some((key, value)) = line.trim().strip_prefix("//").and_then(|l| l.trim().strip_prefix('@')).and_then(|l| l.split_once(char::is_whitespace)) else { continue };
        let value = value.trim().to_string();
        match key {
            "id" => recipe.id = value,
            "version" => recipe.version = value,
            "include" => recipe.include.push(value),
            "exclude" => recipe.exclude.push(value),
            "architecture" => recipe.architecture.push(value),
            _ => {}
        }
    }
    let plain = |text: &str| !text.is_empty() && !text.starts_with('.') && text.chars().all(|c| c.is_ascii_alphanumeric() || "-.".contains(c));
    if !plain(&recipe.id) || !plain(&recipe.version) {
        return None;
    }
    if let Some(text) = block(source, "WindhawkModSettings") {
        let text = text.trim().strip_prefix("/*")?.strip_suffix("*/")?;
        group(YamlLoader::load_from_str(text).ok()?.first()?, "", &mut recipe.settings);
    }
    Some(recipe)
}

/// A group is a list of settings, each a map with one name and some texts about it that start with "$".
fn group(list: &Yaml, before: &str, out: &mut Vec<(String, Setting)>) {
    for one in list.as_vec().into_iter().flatten() {
        for (name, value) in one.as_hash().into_iter().flatten() {
            let Some(name) = name.as_str().map(String::from).or_else(|| name.as_i64().map(|n| n.to_string())).filter(|n| !n.starts_with('$')) else { continue };
            add(value, if before.is_empty() { name } else { format!("{before}.{name}") }, out);
        }
    }
}

fn add(value: &Yaml, name: String, out: &mut Vec<(String, Setting)>) {
    match value {
        Yaml::Boolean(on) => out.push((name, Setting::Number(*on as u32))),
        Yaml::Integer(n) => out.push((name, Setting::Number(*n as u32))),
        // The parser leaves capitals as text, but Windhawk takes them for a yes or no.
        Yaml::String(word) if ["TRUE", "FALSE", "True", "False"].contains(&word.as_str()) => out.push((name, Setting::Number(word.eq_ignore_ascii_case("true") as u32))),
        Yaml::String(word) => out.push((name, Setting::Word(word.clone().into()))),
        Yaml::Array(items) if matches!(items.first(), Some(Yaml::Hash(_))) => group(value, &name, out),
        Yaml::Array(items) => for (i, item) in items.iter().enumerate() {
            let name = format!("{name}[{i}]");
            if item.is_array() { group(item, &name, out) } else { add(item, name, out) }
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOD: &str = r#"// ==WindhawkMod==
// @id              glass-bar
// @name            Glass Bar
// @name:de         Glasleiste
// @version         1.2.3
// @include         explorer.exe
// @include         SearchHost.exe
// @architecture    x86-64
// ==/WindhawkMod==

// ==WindhawkModSettings==
/*
- theme: ""
  $name: Theme
  $options:
  - "": None
  - Glass: Glass
- Size: 52
- Effects:
    - Blur: TRUE
      $description: >-
       More than
        one line
    - Tint: "3A232323"
  $name: Effects
- styles: [""]
- rules:
  - - target: "Notepad.exe"
    - Effects:
      - Blur: false
*/
// ==/WindhawkModSettings==
"#;

    #[test]
    fn a_mod_says_what_it_is_for_and_how_it_starts() {
        let recipe = read(MOD).unwrap();
        assert_eq!((recipe.id.as_str(), recipe.version.as_str()), ("glass-bar", "1.2.3"));
        assert_eq!((recipe.include.len(), recipe.exclude.len(), recipe.architecture.as_slice()), (2, 0, &["x86-64".to_string()][..]));
        let word = |w: &'static str| Setting::Word(w.into());
        assert_eq!(recipe.settings, [
            ("theme", word("")), ("Size", Setting::Number(52)), ("Effects.Blur", Setting::Number(1)), ("Effects.Tint", word("3A232323")), ("styles[0]", word("")),
            ("rules[0].target", word("Notepad.exe")), ("rules[0].Effects.Blur", Setting::Number(0)),
        ].map(|(k, v)| (k.to_string(), v)));
    }


    #[test]
    fn a_name_that_could_leave_its_folder_is_refused() {
        assert_eq!(read(&MOD.replace("glass-bar", r"..\glass")), None);
        assert_eq!(read(&MOD.replace("1.2.3", "../1")), None);
        assert_eq!(read("nothing"), None);
    }
}
