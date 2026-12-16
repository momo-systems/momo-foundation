//! Modular scene document AST, YAML serialization, and undo/redo history.
//!
//! Both the Figma-style visual canvas and the code editor read and write
//! [`Scene`] documents stored under `scenes/<id>.yaml`.

#![warn(missing_docs)]
#![deny(unsafe_code)]

use anyhow::{bail, Context as _, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

/// Default artboard width for `vn` and `chat-vn` scenes.
pub const DEFAULT_ARTBOARD_WIDTH: f32 = 1920.0;
/// Default artboard height for `vn` and `chat-vn` scenes.
pub const DEFAULT_ARTBOARD_HEIGHT: f32 = 1080.0;

/// A single editable scene in a Momo project (`scenes/<id>.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Stable scene identifier (matches filename stem and optional paragraph tag).
    pub id: String,
    /// Human-readable scene name.
    pub name: String,
    /// Artboard width in logical pixels (`1920` for VN/Chat-VN, `1080` for Chat).
    #[serde(default = "default_width")]
    pub width: f32,
    /// Artboard height in logical pixels (`1080` for VN/Chat-VN, `1920` for Chat).
    #[serde(default = "default_height")]
    pub height: f32,
    /// Optional background fill (hex color or `$theme.surface`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Linked Momoscript paragraph tag (`paras/<lang>/<para>.yaml`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub para: Option<String>,
    /// Root-level elements in Z-order (bottom to top).
    #[serde(default)]
    pub nodes: Vec<SceneNode>,
}

const fn default_width() -> f32 {
    DEFAULT_ARTBOARD_WIDTH
}

const fn default_height() -> f32 {
    DEFAULT_ARTBOARD_HEIGHT
}

impl Scene {
    /// Create a new empty scene with the given ID, name, and artboard dimensions.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, width: f32, height: f32) -> Self {
        let id = id.into();
        Self {
            para: Some(id.clone()),
            id,
            name: name.into(),
            width,
            height,
            background: Some("$theme.surface".to_string()),
            nodes: Vec::new(),
        }
    }

    /// Deserialize a [`Scene`] from a YAML string.
    ///
    /// # Errors
    /// Returns an error if the YAML is malformed or missing required fields.
    pub fn from_yaml(yaml: &str) -> Result<Self> {
        serde_yaml::from_str(yaml).context("parsing scene YAML")
    }

    /// Serialize this [`Scene`] to a deterministic YAML string.
    ///
    /// # Errors
    /// Returns an error if serialization fails.
    pub fn to_yaml(&self) -> Result<String> {
        serde_yaml::to_string(self).context("serializing scene YAML")
    }

    /// Find a node by ID anywhere in the scene tree.
    #[must_use]
    pub fn find_node(&self, id: &str) -> Option<&SceneNode> {
        find_in_slice(&self.nodes, id)
    }

    /// Find a mutable node by ID anywhere in the scene tree.
    pub fn find_node_mut(&mut self, id: &str) -> Option<&mut SceneNode> {
        find_in_slice_mut(&mut self.nodes, id)
    }
}

fn find_in_slice<'a>(nodes: &'a [SceneNode], id: &str) -> Option<&'a SceneNode> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_in_slice(&node.children, id) {
            return Some(found);
        }
    }
    None
}

fn find_in_slice_mut<'a>(nodes: &'a mut [SceneNode], id: &str) -> Option<&'a mut SceneNode> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_in_slice_mut(&mut node.children, id) {
            return Some(found);
        }
    }
    None
}

/// One visual or structural element inside a [`Scene`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneNode {
    /// Unique node identifier within the scene.
    pub id: String,
    /// Display name in the Layers tree.
    pub name: String,
    /// Registered element kind (e.g. `rect`, `text`, `sprite`, `dialogue-box`, `phone-frame`).
    pub kind: String,
    /// Optional project-local component ID (`components/<id>.yaml`) this node
    /// was instantiated from. Editing the source component can sync all
    /// linked instances across the project without altering engine templates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_ref: Option<String>,
    /// Whether the node is rendered on the canvas and in playtest.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Whether the node is locked against accidental canvas edits.
    #[serde(default)]
    pub locked: bool,
    /// Position, size, rotation, and anchor.
    #[serde(default)]
    pub transform: Transform,
    /// Visual styling: fills, strokes, corner radius, opacity, shadows, blur.
    #[serde(default)]
    pub appearance: Appearance,
    /// Optional container layout rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    /// Optional typography properties for text-bearing elements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography: Option<Typography>,
    /// Optional interactive bindings and visibility conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
    /// Kind-specific properties (e.g. `text`, `src`, `character`, `pose`).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub props: HashMap<String, serde_json::Value>,
    /// Nested child nodes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<SceneNode>,
}

const fn default_true() -> bool {
    true
}

/// Spatial geometry of a [`SceneNode`] in artboard coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Horizontal position in logical pixels.
    #[serde(default)]
    pub x: f32,
    /// Vertical position in logical pixels.
    #[serde(default)]
    pub y: f32,
    /// Width in logical pixels.
    #[serde(default = "default_node_size")]
    pub width: f32,
    /// Height in logical pixels.
    #[serde(default = "default_node_size")]
    pub height: f32,
    /// Clockwise rotation in degrees.
    #[serde(default)]
    pub rotation: f32,
    /// Normalized X anchor (`0.0` = left, `0.5` = center, `1.0` = right).
    #[serde(default)]
    pub anchor_x: f32,
    /// Normalized Y anchor (`0.0` = top, `0.5` = center, `1.0` = bottom).
    #[serde(default)]
    pub anchor_y: f32,
}

const fn default_node_size() -> f32 {
    200.0
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: default_node_size(),
            height: default_node_size(),
            rotation: 0.0,
            anchor_x: 0.0,
            anchor_y: 0.0,
        }
    }
}

/// Visual styling properties shared by all scene nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    /// Ordered background/surface fills.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<Fill>,
    /// Ordered border strokes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Stroke>,
    /// Uniform or per-corner radius in logical pixels.
    #[serde(default)]
    pub corner_radius: CornerRadius,
    /// Layer opacity in `[0.0, 1.0]`.
    #[serde(default = "default_one")]
    pub opacity: f32,
    /// Drop shadows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shadows: Vec<Shadow>,
    /// Layer/backdrop blur radius in pixels.
    #[serde(default)]
    pub blur: f32,
}

const fn default_one() -> f32 {
    1.0
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            fills: Vec::new(),
            strokes: Vec::new(),
            corner_radius: CornerRadius::default(),
            opacity: 1.0,
            shadows: Vec::new(),
            blur: 0.0,
        }
    }
}

/// A fill layer on a [`SceneNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Fill {
    /// Solid hex color or `$theme.*` token.
    Solid {
        /// Color literal or token reference.
        color: String,
    },
    /// Two-stop linear gradient.
    LinearGradient {
        /// Start color or token reference.
        from: String,
        /// End color or token reference.
        to: String,
        /// Angle in degrees.
        #[serde(default)]
        angle: f32,
    },
    /// Image asset fill.
    Image {
        /// Relative asset path.
        src: String,
        /// CSS-like fit mode (`cover`, `contain`, `fill`).
        #[serde(default = "default_cover")]
        fit: String,
    },
}

fn default_cover() -> String {
    "cover".to_string()
}

/// A border stroke on a [`SceneNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// Stroke color or `$theme.*` token.
    pub color: String,
    /// Stroke width in logical pixels.
    pub width: f32,
}

/// Corner radius specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CornerRadius {
    /// Same radius on all four corners.
    Uniform(f32),
    /// Individual corner radii `[top_left, top_right, bottom_right, bottom_left]`.
    PerCorner([f32; 4]),
}

impl Default for CornerRadius {
    fn default() -> Self {
        Self::Uniform(0.0)
    }
}

/// A drop shadow effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    /// Shadow color (hex or `rgba(...)`).
    pub color: String,
    /// Horizontal offset in pixels.
    pub x: f32,
    /// Vertical offset in pixels.
    pub y: f32,
    /// Blur radius in pixels.
    pub blur: f32,
}

/// Container auto-layout properties.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Stack direction (`row` or `column`).
    pub direction: String,
    /// Gap between children in pixels.
    #[serde(default)]
    pub gap: f32,
    /// Inner padding in pixels.
    #[serde(default)]
    pub padding: f32,
    /// Main-axis alignment (`start`, `center`, `end`, `space-between`).
    #[serde(default = "default_start")]
    pub align: String,
}

fn default_start() -> String {
    "start".to_string()
}

/// Typography properties for text-bearing nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Typography {
    /// Font family name or `$theme.font`.
    #[serde(default = "default_font")]
    pub font_family: String,
    /// Font size in logical pixels.
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    /// CSS numeric weight (`100`..`900`).
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    /// Line height multiplier.
    #[serde(default = "default_line_height")]
    pub line_height: f32,
    /// Letter spacing in pixels.
    #[serde(default)]
    pub letter_spacing: f32,
    /// Text alignment (`left`, `center`, `right`).
    #[serde(default = "default_left")]
    pub align: String,
    /// Text color or `$theme.text`.
    #[serde(default = "default_text_color")]
    pub color: String,
}

fn default_font() -> String {
    "$theme.font".to_string()
}

const fn default_font_size() -> f32 {
    28.0
}

const fn default_font_weight() -> u16 {
    400
}

const fn default_line_height() -> f32 {
    1.4
}

fn default_left() -> String {
    "left".to_string()
}

fn default_text_color() -> String {
    "$theme.text".to_string()
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            font_family: default_font(),
            font_size: default_font_size(),
            font_weight: default_font_weight(),
            line_height: default_line_height(),
            letter_spacing: 0.0,
            align: default_left(),
            color: default_text_color(),
        }
    }
}

/// Interactive trigger and conditional visibility attached to a [`SceneNode`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Interaction {
    /// Action on click (`advance`, `jump:<scene>`, `signal:<event>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_click: Option<String>,
    /// Optional condition expression controlling visibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_when: Option<String>,
}

/// Linear undo/redo history stack over [`Scene`] snapshots.
#[derive(Debug, Clone, Default)]
pub struct SceneHistory {
    past: Vec<Scene>,
    future: Vec<Scene>,
}

impl SceneHistory {
    /// Create an empty history stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record the state prior to a mutation, clearing any redo branch.
    pub fn push(&mut self, previous: Scene) {
        self.past.push(previous);
        self.future.clear();
    }

    /// Returns `true` if an undo step is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Returns `true` if a redo step is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Undo to the previous scene snapshot, pushing `current` onto the redo stack.
    pub fn undo(&mut self, current: Scene) -> Option<Scene> {
        let prev = self.past.pop()?;
        self.future.push(current);
        Some(prev)
    }

    /// Redo to the next scene snapshot, pushing `current` onto the undo stack.
    pub fn redo(&mut self, current: Scene) -> Option<Scene> {
        let next = self.future.pop()?;
        self.past.push(current);
        Some(next)
    }
}

/// Summary of a scene file inside a project's `scenes/` directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSummary {
    /// Scene identifier (filename stem).
    pub id: String,
    /// Human-readable scene name.
    pub name: String,
}

/// List all scenes under `<project_dir>/scenes/*.yaml`, sorted by ID.
///
/// # Errors
/// Returns an error if reading the directory or parsing a scene file fails.
pub fn list_scenes(project_dir: &Path) -> Result<Vec<SceneSummary>> {
    let dir = project_dir.join("scenes");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
            let yaml = fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            let scene = Scene::from_yaml(&yaml)?;
            out.push(SceneSummary {
                id: scene.id,
                name: scene.name,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Resolve the path `<project_dir>/scenes/<id>.yaml`, rejecting path traversal.
///
/// # Errors
/// Returns an error if `id` is empty or contains path separators.
pub fn scene_path(project_dir: &Path, id: &str) -> Result<PathBuf> {
    let clean = id.trim();
    if clean.is_empty() || clean.contains('/') || clean.contains('\\') || clean.contains("..") {
        bail!("invalid scene id {id:?}");
    }
    Ok(project_dir.join("scenes").join(format!("{clean}.yaml")))
}

/// Load a [`Scene`] from `<project_dir>/scenes/<id>.yaml`.
///
/// # Errors
/// Returns an error if the file cannot be read or parsed.
pub fn load_scene(project_dir: &Path, id: &str) -> Result<Scene> {
    let path = scene_path(project_dir, id)?;
    let yaml = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    Scene::from_yaml(&yaml)
}

/// Save a [`Scene`] to `<project_dir>/scenes/<scene.id>.yaml`.
///
/// # Errors
/// Returns an error if the directory cannot be created or the file cannot be written.
pub fn save_scene(project_dir: &Path, scene: &Scene) -> Result<PathBuf> {
    let path = scene_path(project_dir, &scene.id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let yaml = scene.to_yaml()?;
    fs::write(&path, yaml).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// Delete `<project_dir>/scenes/<id>.yaml`.
///
/// # Errors
/// Returns an error if the scene ID is invalid or removal fails.
pub fn delete_scene(project_dir: &Path, id: &str) -> Result<()> {
    let path = scene_path(project_dir, id)?;
    if path.exists() {
        fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

/// A reusable project-local component (`components/<id>.yaml`) copied from a
/// template or created by the author.
///
/// Editing a [`ComponentDef`] only affects the current project; built-in
/// engine templates are never mutated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    /// Stable component identifier (matches filename stem).
    pub id: String,
    /// Human-readable component name.
    pub name: String,
    /// Palette category (e.g. `vn`, `chat`, `ui`, `custom`).
    #[serde(default = "default_component_category")]
    pub category: String,
    /// Prototype node whose styling, size, props, and children are cloned into instances.
    pub node: SceneNode,
}

fn default_component_category() -> String {
    "custom".to_string()
}

impl ComponentDef {
    /// Deserialize a [`ComponentDef`] from YAML.
    ///
    /// # Errors
    /// Returns an error if the YAML is malformed.
    pub fn from_yaml(yaml: &str) -> Result<Self> {
        serde_yaml::from_str(yaml).context("parsing component YAML")
    }

    /// Serialize this [`ComponentDef`] to YAML.
    ///
    /// # Errors
    /// Returns an error if serialization fails.
    pub fn to_yaml(&self) -> Result<String> {
        serde_yaml::to_string(self).context("serializing component YAML")
    }

    /// Instantiate this component as a [`SceneNode`] placed at `(x, y)` with a fresh `instance_id`.
    #[must_use]
    pub fn instantiate(&self, instance_id: impl Into<String>, x: f32, y: f32) -> SceneNode {
        let mut instance = self.node.clone();
        instance.id = instance_id.into();
        instance.name = self.name.clone();
        instance.component_ref = Some(self.id.clone());
        instance.transform.x = x;
        instance.transform.y = y;
        instance
    }
}

/// Summary of a project-local component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentSummary {
    /// Component identifier.
    pub id: String,
    /// Human-readable component name.
    pub name: String,
    /// Category label.
    pub category: String,
}

/// Resolve `<project_dir>/components/<id>.yaml`, rejecting path traversal.
///
/// # Errors
/// Returns an error if `id` is empty or contains path separators.
pub fn component_path(project_dir: &Path, id: &str) -> Result<PathBuf> {
    let clean = id.trim();
    if clean.is_empty() || clean.contains('/') || clean.contains('\\') || clean.contains("..") {
        bail!("invalid component id {id:?}");
    }
    Ok(project_dir.join("components").join(format!("{clean}.yaml")))
}

/// List all project-local components under `<project_dir>/components/*.yaml`.
///
/// # Errors
/// Returns an error if reading or parsing a component file fails.
pub fn list_components(project_dir: &Path) -> Result<Vec<ComponentSummary>> {
    let dir = project_dir.join("components");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
            let yaml = fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            let comp = ComponentDef::from_yaml(&yaml)?;
            out.push(ComponentSummary {
                id: comp.id,
                name: comp.name,
                category: comp.category,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Load a [`ComponentDef`] from `<project_dir>/components/<id>.yaml`.
///
/// # Errors
/// Returns an error if the file cannot be read or parsed.
pub fn load_component(project_dir: &Path, id: &str) -> Result<ComponentDef> {
    let path = component_path(project_dir, id)?;
    let yaml = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    ComponentDef::from_yaml(&yaml)
}

/// Save a [`ComponentDef`] to `<project_dir>/components/<component.id>.yaml`.
///
/// # Errors
/// Returns an error if the directory cannot be created or the file cannot be written.
pub fn save_component(project_dir: &Path, component: &ComponentDef) -> Result<PathBuf> {
    let path = component_path(project_dir, &component.id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let yaml = component.to_yaml()?;
    fs::write(&path, yaml).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// Delete `<project_dir>/components/<id>.yaml`.
///
/// # Errors
/// Returns an error if the component ID is invalid or removal fails.
pub fn delete_component(project_dir: &Path, id: &str) -> Result<()> {
    let path = component_path(project_dir, id)?;
    if path.exists() {
        fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

/// Propagate edits on `component` to every linked instance (`component_ref == Some(component.id)`)
/// across all `scenes/*.yaml` in `project_dir`.
///
/// Preserves each instance's `id`, `name`, position (`x`, `y`), `rotation`,
/// `visible`, and `locked` flags while updating its `kind`, size, `appearance`,
/// `layout`, `typography`, `interaction`, `props`, and `children`.
///
/// Returns the number of instances updated.
///
/// # Errors
/// Returns an error if reading or writing any scene file fails.
pub fn sync_component_instances(project_dir: &Path, component: &ComponentDef) -> Result<usize> {
    let summaries = list_scenes(project_dir)?;
    let mut updated = 0usize;
    for summary in summaries {
        let mut scene = load_scene(project_dir, &summary.id)?;
        let count = sync_nodes_recursive(&mut scene.nodes, component);
        if count > 0 {
            save_scene(project_dir, &scene)?;
            updated += count;
        }
    }
    Ok(updated)
}

fn sync_nodes_recursive(nodes: &mut [SceneNode], component: &ComponentDef) -> usize {
    let mut count = 0usize;
    for node in nodes {
        if node.component_ref.as_deref() == Some(component.id.as_str()) {
            node.kind = component.node.kind.clone();
            node.transform.width = component.node.transform.width;
            node.transform.height = component.node.transform.height;
            node.appearance = component.node.appearance.clone();
            node.layout = component.node.layout.clone();
            node.typography = component.node.typography.clone();
            node.interaction = component.node.interaction.clone();
            node.props = component.node.props.clone();
            node.children = component.node.children.clone();
            count += 1;
        }
        if !node.children.is_empty() {
            count += sync_nodes_recursive(&mut node.children, component);
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_round_trips_through_yaml() {
        let mut scene = Scene::new("intro", "Opening Bedroom", 1920.0, 1080.0);
        scene.nodes.push(SceneNode {
            id: "bg".to_string(),
            name: "Background".to_string(),
            kind: "rect".to_string(),
            component_ref: None,
            visible: true,
            locked: false,
            transform: Transform {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
                ..Default::default()
            },
            appearance: Appearance {
                fills: vec![Fill::Solid {
                    color: "$theme.surface".to_string(),
                }],
                corner_radius: CornerRadius::Uniform(16.0),
                opacity: 0.95,
                ..Default::default()
            },
            layout: None,
            typography: Some(Typography::default()),
            interaction: Some(Interaction {
                on_click: Some("advance".to_string()),
                visible_when: None,
            }),
            props: HashMap::new(),
            children: Vec::new(),
        });

        let yaml = scene.to_yaml().unwrap();
        let parsed = Scene::from_yaml(&yaml).unwrap();
        assert_eq!(parsed, scene);
        assert!(parsed.find_node("bg").is_some());
    }

    #[test]
    fn empty_appearance_collections_are_omitted_and_reload_as_empty() {
        let mut scene = Scene::new("intro", "Opening", 1920.0, 1080.0);
        scene.nodes.push(SceneNode {
            id: "frame".to_string(),
            name: "Frame".to_string(),
            kind: "rect".to_string(),
            component_ref: None,
            visible: true,
            locked: false,
            transform: Transform::default(),
            appearance: Appearance::default(),
            layout: None,
            typography: None,
            interaction: None,
            props: HashMap::new(),
            children: Vec::new(),
        });

        let yaml = scene.to_yaml().expect("scene serializes");
        for key in ["fills", "strokes", "shadows", "props"] {
            assert!(
                !yaml.contains(&format!("{key}:")),
                "empty `{key}` should not be serialized, got:\n{yaml}"
            );
        }

        let parsed = Scene::from_yaml(&yaml).expect("omitted collections deserialize");
        let node = parsed.find_node("frame").expect("frame node persists");
        assert!(node.appearance.fills.is_empty());
        assert!(node.appearance.strokes.is_empty());
        assert!(node.appearance.shadows.is_empty());
        assert!(node.props.is_empty());
    }

    #[test]
    fn history_supports_undo_redo_and_clears_future_on_new_edit() {
        let s0 = Scene::new("s", "Initial", 1920.0, 1080.0);
        let s1 = Scene::new("s", "Moved", 1920.0, 1080.0);
        let s2 = Scene::new("s", "Recolored", 1920.0, 1080.0);

        let mut history = SceneHistory::new();
        assert!(!history.can_undo());
        assert!(!history.can_redo());

        history.push(s0.clone());
        assert!(history.can_undo());

        let undone = history.undo(s1.clone()).unwrap();
        assert_eq!(undone.name, "Initial");
        assert!(history.can_redo());

        let redone = history.redo(undone).unwrap();
        assert_eq!(redone.name, "Moved");

        history.push(s1);
        assert!(!history.can_redo());
        let back = history.undo(s2).unwrap();
        assert_eq!(back.name, "Moved");
    }

    #[test]
    fn scene_path_rejects_traversal() {
        let root = Path::new("/tmp/proj");
        assert!(scene_path(root, "../evil").is_err());
        assert!(scene_path(root, "a/b").is_err());
        assert!(scene_path(root, "").is_err());
        assert!(scene_path(root, "start").is_ok());
    }

    #[test]
    fn component_edits_sync_to_all_instances_and_preserve_positions() {
        let dir = std::env::temp_dir().join(format!("momo_comp_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut proto = SceneNode {
            id: "proto".to_string(),
            name: "Pill".to_string(),
            kind: "rect".to_string(),
            component_ref: None,
            visible: true,
            locked: false,
            transform: Transform {
                width: 240.0,
                height: 64.0,
                ..Default::default()
            },
            appearance: Appearance {
                fills: vec![Fill::Solid {
                    color: "#FF6F6B".to_string(),
                }],
                corner_radius: CornerRadius::Uniform(32.0),
                ..Default::default()
            },
            layout: None,
            typography: None,
            interaction: None,
            props: HashMap::new(),
            children: Vec::new(),
        };

        let mut comp = ComponentDef {
            id: "pill-btn".to_string(),
            name: "Pill Button".to_string(),
            category: "ui".to_string(),
            node: proto.clone(),
        };
        save_component(&dir, &comp).unwrap();

        let mut scene = Scene::new("s1", "Scene 1", 1920.0, 1080.0);
        scene.nodes.push(comp.instantiate("btn_a", 100.0, 200.0));
        scene.nodes.push(comp.instantiate("btn_b", 400.0, 500.0));
        save_scene(&dir, &scene).unwrap();

        // Author edits the project component's fill color and width.
        proto.appearance.fills = vec![Fill::Solid {
            color: "#45B787".to_string(),
        }];
        proto.transform.width = 300.0;
        comp.node = proto;
        save_component(&dir, &comp).unwrap();

        let count = sync_component_instances(&dir, &comp).unwrap();
        assert_eq!(count, 2);

        let reloaded = load_scene(&dir, "s1").unwrap();
        assert_eq!(reloaded.nodes[0].transform.x, 100.0);
        assert_eq!(reloaded.nodes[1].transform.x, 400.0);
        assert_eq!(reloaded.nodes[0].transform.width, 300.0);
        assert_eq!(
            reloaded.nodes[1].appearance.fills,
            vec![Fill::Solid {
                color: "#45B787".to_string()
            }]
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
