//! Titles of views on sheets: viewport title types (a bubble with the
//! drawing's number, sizes, scale, underline) and each viewport's own
//! number, title type and whether it shows a title (see
//! `cc_core::viewport_title`).

use super::edit;
use super::views::{sheet, view_out};
use crate::error::{EngineError, Result};
use crate::refs::{self, Ref};
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use crate::t;
use cc_core::viewport_title::{MAX_NUMBER, ViewportTitleStyle, is_viewport_title_type};
use cc_core::{ElementType, ElementTypeId, Project, TypeData, ViewKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The style is within its limits.
pub(crate) fn check_style(style: &ViewportTitleStyle) -> Result<()> {
    let mut copy = *style;
    if copy.repair() > 0 {
        return Err(EngineError::invalid(format!(
            "a viewport title's bubble_size, number_size, name_size and scale_size are from {} to {} mm",
            cc_core::viewport_title::MIN_SIZE,
            cc_core::viewport_title::MAX_SIZE
        )));
    }
    Ok(())
}

/// Create a viewport title type: how sheets title the views placed on
/// them. `style` changes the default style (the titles sheets have always
/// drawn: the view's name, its scale under it and an underline), shaped
/// like `params.style` in `type_get`: `bubble` (a circle with the
/// drawing's number left of the name), `bubble_size` (its diameter),
/// `number_size`, `name_size`, `scale_size` (paper mm), `show_scale` and
/// `underline`. A viewport is titled with its own type
/// (`sheet_viewport_set` `title_type`), else the project's first, else the
/// default style; `type_set` changes the type.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ViewportTitleTypeCreate {
    /// Type name (default: the language's name for a viewport title).
    #[serde(default)]
    pub name: Option<String>,
    /// Fields of the style to change from the default.
    #[serde(default)]
    pub style: Option<Value>,
}

impl Command for ViewportTitleTypeCreate {
    const NAME: &'static str = "viewport_title_type_create";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let base = ViewportTitleStyle::default();
        let style: ViewportTitleStyle = match &self.style {
            Some(patch) => {
                super::patch_value(&base, patch).map_err(|e| EngineError::invalid(format!("style: {}", e.message)))?
            }
            None => base,
        };
        check_style(&style)?;
        let taken = |n: &str| p.viewport_title_types().any(|t| t.name.trim() == n.trim());
        let name = match &self.name {
            Some(n) if n.trim().is_empty() || taken(n) => {
                return Err(EngineError::invalid(format!("the name '{n}' is empty or already used")));
            }
            Some(n) => n.trim().to_string(),
            None => {
                let base = t!("tpl-viewport-title");
                (1..1000)
                    .map(|i| if i == 1 { base.clone() } else { format!("{base} {i}") })
                    .find(|n| !taken(n))
                    .unwrap_or(base)
            }
        };
        let id = edit(s, t!("tx-create-viewport-title-type"), |e| {
            let id = ElementTypeId(e.alloc_id());
            let data = TypeData::ViewportTitle { style };
            Ok(e.add_type(ElementType { id, name, data, info: Default::default(), uid: Default::default() }))
        })?;
        Ok(super::types::type_out(s, id))
    }
}

/// A viewport title type by id or name.
fn title_type(p: &Project, r: &Ref) -> Result<ElementTypeId> {
    let id = match r {
        Ref::Name(n) => {
            let found: Vec<_> = p.viewport_title_types().filter(|t| t.name.trim() == n.trim()).map(|t| t.id).collect();
            match found[..] {
                [id] => id,
                [] => return Err(EngineError::not_found(format!("no viewport title type named '{n}'"))),
                _ => return Err(EngineError::invalid(format!("several viewport title types are named '{n}'"))),
            }
        }
        r => refs::element_type(p, r)?,
    };
    if !is_viewport_title_type(p.element_type(id)) {
        return Err(EngineError::invalid(format!("type {} is not a viewport title type", id.0)));
    }
    Ok(id)
}

/// Change how a view placed on a sheet is titled, in one undo step: its
/// drawing `number` (written in its title's bubble and in the view's
/// section and callout marks as `{Number}`; empty for its place on the
/// sheet, 1 for the first viewport), `hide_title` (no title under it, as
/// for a notes view) and `title_type` (a viewport title type id or name,
/// or `null` for the project's first). Fields left out keep their value.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SheetViewportSet {
    /// Sheet id, name or number.
    pub sheet: Ref,
    /// The placed view (id or name).
    pub view: Ref,
    /// The drawing's number on the sheet (one line of at most 16 characters; empty: its place).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Draw no title under the viewport (`false` shows it again).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_title: Option<bool>,
    /// Viewport title type id or name, or `null` for the project's first.
    #[serde(default, deserialize_with = "refs::nullable", skip_serializing_if = "Option::is_none")]
    pub title_type: Option<Option<Ref>>,
}

impl Command for SheetViewportSet {
    const NAME: &'static str = "sheet_viewport_set";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let sheet_id = sheet(p, &self.sheet)?;
        let view = refs::view(p, &self.view)?;
        let placed = matches!(&p.view(sheet_id).map(|v| &v.kind), Some(ViewKind::Sheet { viewports, .. })
            if viewports.iter().any(|vp| vp.view == view));
        if !placed {
            return Err(EngineError::not_found("the view is not on this sheet"));
        }
        if let Some(n) = &self.number
            && (n.chars().count() > MAX_NUMBER || n.chars().any(char::is_control))
        {
            return Err(EngineError::invalid(format!("number must be one line of at most {MAX_NUMBER} characters")));
        }
        let title_type =
            self.title_type.as_ref().map(|r| r.as_ref().map(|r| title_type(p, r)).transpose()).transpose()?;
        edit(s, t!("tx-set-viewport"), |e| {
            let Some(ViewKind::Sheet { viewports, .. }) = e.view_mut(sheet_id).map(|v| &mut v.kind) else {
                return Err(EngineError::not_found("sheet"));
            };
            let vp =
                viewports.iter_mut().find(|vp| vp.view == view).ok_or_else(|| EngineError::not_found("viewport"))?;
            if let Some(n) = &self.number {
                vp.number = n.trim().to_string();
            }
            if let Some(hide) = self.hide_title {
                vp.hide_title = hide;
            }
            if let Some(t) = title_type {
                vp.title_type = t;
            }
            Ok(())
        })?;
        Ok(view_out(s, sheet_id))
    }
}
