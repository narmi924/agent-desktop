use super::CommandContext;
use super::action_guards::ActionGuards;
use crate::HumanInput;

impl CommandContext {
    pub fn with_style(self, style: super::action_guards::InputStyle) -> Self {
        self.with_headed(style.headed)
            .with_human(style.human)
            .with_guards(style.guards)
    }

    pub fn with_guards(mut self, guards: ActionGuards) -> Self {
        self.options.guards = guards;
        self
    }

    pub fn guards(&self) -> &ActionGuards {
        &self.options.guards
    }

    pub fn with_human(mut self, human: Option<HumanInput>) -> Self {
        self.options.human = human;
        self
    }

    pub fn human(&self) -> Option<HumanInput> {
        self.options.human
    }

    /// Scopes the next ref action to a captured selected tab, and to the
    /// document a page choice was captured in, so dispatch confirms the tab is
    /// still the one in front before it acts.
    pub(crate) fn with_selected_tab(
        mut self,
        tab: crate::RefEntry,
        document: Option<crate::RefEntry>,
    ) -> Self {
        self.options.selected_tab = Some((tab, document));
        self
    }

    pub(crate) fn selected_tab(&self) -> Option<(&crate::RefEntry, Option<&crate::RefEntry>)> {
        self.options
            .selected_tab
            .as_ref()
            .map(|(tab, document)| (tab, document.as_ref()))
    }
}
