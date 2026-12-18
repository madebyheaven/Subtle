// A newly created taskbar can accept window messages while Explorer is
// still bringing up its XAML services. Require a stable, responsive host.
#[derive(Default)]
pub struct Gate {
    host: Option<(usize, u32)>,
    since: u64,
}
impl Gate {
    pub fn ready(&mut self, host: Option<(usize, u32)>, ms: u64, logon: bool) -> bool {
        if self.host != host {
            self.host = host;
            self.since = ms;
        }
        host.is_some() && ms.saturating_sub(self.since) >= if logon { 4000 } else { 1000 }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waits_for_responsive_shell() {
        let mut g = Gate::default();
        assert!(!g.ready(None, 4000, false));
        assert!(!g.ready(Some((1, 2)), 4300, false));
        assert!(!g.ready(None, 5200, false));
        assert!(!g.ready(Some((1, 2)), 5300, false));
        assert!(g.ready(Some((1, 2)), 6300, false));
    }
    #[test]
    fn restarting_explorer_resets_logon_delay() {
        let mut g = Gate::default();
        for (host, ms) in [((1, 2), 0), ((1, 2), 1500), ((1, 3), 4000), ((2, 3), 7900)] {
            assert!(!g.ready(Some(host), ms, true));
        }
        assert!(g.ready(Some((2, 3)), 11900, true));
    }
}
