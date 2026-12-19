use ide_editor::TabId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneId {
    Primary,
    Secondary,
}

/// Manages a two-pane (Primary / Secondary) split editor layout while keeping `TabManager`
/// as the single source of truth for open buffers, highlights, and LSP versions.
#[derive(Debug, Clone)]
pub struct SplitPaneManager {
    pub secondary_open: bool,
    pub focused: PaneId,
    pub split_ratio: f32,
    primary_tabs: Vec<TabId>,
    primary_active: Option<TabId>,
    secondary_tabs: Vec<TabId>,
    secondary_active: Option<TabId>,
}

impl Default for SplitPaneManager {
    fn default() -> Self {
        Self {
            secondary_open: false,
            focused: PaneId::Primary,
            split_ratio: 0.5,
            primary_tabs: Vec::new(),
            primary_active: None,
            secondary_tabs: Vec::new(),
            secondary_active: None,
        }
    }
}

impl SplitPaneManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tabs_for(&self, pane: PaneId) -> &[TabId] {
        match pane {
            PaneId::Primary => &self.primary_tabs,
            PaneId::Secondary => &self.secondary_tabs,
        }
    }

    pub fn active_for(&self, pane: PaneId) -> Option<TabId> {
        match pane {
            PaneId::Primary => self.primary_active,
            PaneId::Secondary => self.secondary_active,
        }
    }

    pub fn focused_active(&self) -> Option<TabId> {
        self.active_for(self.focused)
    }

    pub fn set_focused(&mut self, pane: PaneId) {
        if pane == PaneId::Secondary && !self.secondary_open {
            self.focused = PaneId::Primary;
        } else {
            self.focused = pane;
        }
    }

    pub fn set_active_in_pane(&mut self, pane: PaneId, id: TabId) {
        let list = match pane {
            PaneId::Primary => &mut self.primary_tabs,
            PaneId::Secondary => &mut self.secondary_tabs,
        };
        if !list.contains(&id) {
            list.push(id);
        }
        match pane {
            PaneId::Primary => self.primary_active = Some(id),
            PaneId::Secondary => {
                self.secondary_open = true;
                self.secondary_active = Some(id);
            }
        }
        self.focused = pane;
    }

    /// Opens or focuses `id` inside whichever pane currently has focus.
    pub fn open_in_focused(&mut self, id: TabId) {
        let pane = if self.secondary_open {
            self.focused
        } else {
            PaneId::Primary
        };
        self.set_active_in_pane(pane, id);
    }

    /// Opens `id` in the right (Secondary) pane and focuses it.
    pub fn split_right(&mut self, id: TabId) {
        self.secondary_open = true;
        if !self.secondary_tabs.contains(&id) {
            self.secondary_tabs.push(id);
        }
        self.secondary_active = Some(id);
        self.focused = PaneId::Secondary;
    }

    /// Toggles the Secondary pane (`Ctrl+\`). When closing, merges Secondary tabs back into Primary.
    pub fn toggle_split(&mut self, fallback_active: Option<TabId>) {
        if self.secondary_open {
            self.close_secondary_pane();
        } else if let Some(id) = self.focused_active().or(fallback_active) {
            self.split_right(id);
        } else {
            self.secondary_open = true;
            self.focused = PaneId::Secondary;
        }
    }

    /// Closes the Secondary pane, merging any unique tabs back into Primary.
    pub fn close_secondary_pane(&mut self) {
        let merged = std::mem::take(&mut self.secondary_tabs);
        for id in merged {
            if !self.primary_tabs.contains(&id) {
                self.primary_tabs.push(id);
            }
        }
        if self.primary_active.is_none() {
            self.primary_active = self
                .secondary_active
                .or_else(|| self.primary_tabs.first().copied());
        }
        self.secondary_active = None;
        self.secondary_open = false;
        self.focused = PaneId::Primary;
    }

    pub fn is_open_anywhere(&self, id: TabId) -> bool {
        self.primary_tabs.contains(&id) || self.secondary_tabs.contains(&id)
    }

    /// Removes `id` from `pane`. Returns `true` if `id` is no longer present in any pane
    /// (meaning the underlying `EditorTab` should be closed in `TabManager`).
    pub fn close_tab_in_pane(&mut self, pane: PaneId, id: TabId) -> bool {
        let (list, active) = match pane {
            PaneId::Primary => (&mut self.primary_tabs, &mut self.primary_active),
            PaneId::Secondary => (&mut self.secondary_tabs, &mut self.secondary_active),
        };
        if let Some(pos) = list.iter().position(|&t| t == id) {
            list.remove(pos);
            if *active == Some(id) {
                if list.is_empty() {
                    *active = None;
                } else {
                    let next = pos.min(list.len() - 1);
                    *active = Some(list[next]);
                }
            }
        }

        if pane == PaneId::Secondary && self.secondary_tabs.is_empty() {
            self.secondary_open = false;
            self.focused = PaneId::Primary;
        }

        !self.is_open_anywhere(id)
    }

    /// Closes every tab in `pane` except `keep_id`.
    /// Returns the list of `TabId`s no longer referenced by either pane.
    pub fn close_others_in_pane(&mut self, pane: PaneId, keep_id: TabId) -> Vec<TabId> {
        let removed: Vec<TabId> = self
            .tabs_for(pane)
            .iter()
            .copied()
            .filter(|&id| id != keep_id)
            .collect();
        let mut orphaned = Vec::new();
        for id in removed {
            if self.close_tab_in_pane(pane, id) {
                orphaned.push(id);
            }
        }
        if self.tabs_for(pane).contains(&keep_id) {
            self.set_active_in_pane(pane, keep_id);
        }
        orphaned
    }

    /// Closes every tab in `pane`. Returns orphaned `TabId`s.
    pub fn close_all_in_pane(&mut self, pane: PaneId) -> Vec<TabId> {
        let removed: Vec<TabId> = self.tabs_for(pane).to_vec();
        let mut orphaned = Vec::new();
        for id in removed {
            if self.close_tab_in_pane(pane, id) {
                orphaned.push(id);
            }
        }
        orphaned
    }

    /// Cycles to the next open tab in `pane` (`Ctrl+Tab`).
    pub fn cycle_next_tab(&mut self, pane: PaneId) -> Option<TabId> {
        let list = self.tabs_for(pane);
        if list.is_empty() {
            return None;
        }
        let next = match self
            .active_for(pane)
            .and_then(|cur| list.iter().position(|&t| t == cur))
        {
            Some(idx) => list[(idx + 1) % list.len()],
            None => list[0],
        };
        self.set_active_in_pane(pane, next);
        Some(next)
    }

    #[cfg(test)]
    pub fn has_any_tabs(&self) -> bool {
        !self.primary_tabs.is_empty() || !self.secondary_tabs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_focuses_cycles_and_closes_tabs_across_panes() {
        let mut mgr = SplitPaneManager::new();
        let t1 = TabId(1);
        let t2 = TabId(2);
        let t3 = TabId(3);

        mgr.open_in_focused(t1);
        mgr.open_in_focused(t2);
        assert!(!mgr.secondary_open);
        assert_eq!(mgr.focused, PaneId::Primary);
        assert_eq!(mgr.active_for(PaneId::Primary), Some(t2));

        // Ctrl+Tab cycles Primary from t2 -> t1
        assert_eq!(mgr.cycle_next_tab(PaneId::Primary), Some(t1));
        assert_eq!(mgr.active_for(PaneId::Primary), Some(t1));

        // Split Right opens t2 in Secondary and shifts focus there.
        mgr.split_right(t2);
        assert!(mgr.secondary_open);
        assert_eq!(mgr.focused, PaneId::Secondary);
        assert_eq!(mgr.active_for(PaneId::Secondary), Some(t2));

        // New file opens into focused Secondary pane.
        mgr.open_in_focused(t3);
        assert_eq!(mgr.tabs_for(PaneId::Secondary), &[t2, t3]);
        assert_eq!(mgr.active_for(PaneId::Secondary), Some(t3));

        // Closing t2 in Secondary leaves t2 alive in Primary (not orphaned).
        assert!(!mgr.close_tab_in_pane(PaneId::Secondary, t2));
        assert!(mgr.is_open_anywhere(t2));

        // Close Others in Primary keeps t1 and orphans t2.
        let orphaned = mgr.close_others_in_pane(PaneId::Primary, t1);
        assert_eq!(orphaned, vec![t2]);
        assert_eq!(mgr.tabs_for(PaneId::Primary), &[t1]);

        // Toggling split merges Secondary (t3) back into Primary and closes Secondary.
        mgr.toggle_split(None);
        assert!(!mgr.secondary_open);
        assert_eq!(mgr.focused, PaneId::Primary);
        assert_eq!(mgr.tabs_for(PaneId::Primary), &[t1, t3]);

        // Close All orphans both t1 and t3.
        let all_orphaned = mgr.close_all_in_pane(PaneId::Primary);
        assert_eq!(all_orphaned, vec![t1, t3]);
        assert!(!mgr.has_any_tabs());
    }
}
