use std::collections::{HashMap, HashSet};

use super::ProcessInfo;

/// The parent links of a process snapshot. A reused PID can leave a cycle in
/// them: every walk visits a process once.
pub(crate) struct ProcessTree<'a> {
    by_pid: HashMap<u32, &'a ProcessInfo>,
    children: HashMap<u32, Vec<u32>>,
}

impl<'a> ProcessTree<'a> {
    pub(crate) fn new(processes: &'a [ProcessInfo]) -> Self {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for process in processes {
            children
                .entry(process.parent_pid)
                .or_default()
                .push(process.pid);
        }
        Self {
            by_pid: processes.iter().map(|p| (p.pid, p)).collect(),
            children,
        }
    }

    pub(crate) fn get(&self, pid: u32) -> Option<&'a ProcessInfo> {
        self.by_pid.get(&pid).copied()
    }

    /// `pid` and its ancestors, nearest first. The last one may have ended
    /// before the snapshot was taken.
    pub(crate) fn lineage(&self, pid: u32) -> Vec<u32> {
        Self::lineage_from(pid, |pid| self.get(pid).map(|p| p.parent_pid))
    }

    /// Also used when the OS can provide parent links on demand, without
    /// taking a snapshot of every process to follow a few audio clients.
    pub(crate) fn lineage_from(pid: u32, parent: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        let mut lineage = vec![pid];
        let mut cursor = pid;
        while let Some(next) = parent(cursor) {
            cursor = next;
            if cursor == 0 || lineage.contains(&cursor) {
                break;
            }
            lineage.push(cursor);
        }
        lineage
    }

    /// `roots` and every process under them, in PID order.
    pub(crate) fn with_descendants(&self, roots: &[u32]) -> Vec<u32> {
        let mut found = HashSet::new();
        let mut pending = roots.to_vec();
        while let Some(pid) = pending.pop() {
            if found.insert(pid) {
                pending.extend(self.children.get(&pid).into_iter().flatten());
            }
        }
        let mut found: Vec<u32> = found.into_iter().collect();
        found.sort_unstable();
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Processes given as `(pid, parent_pid)`.
    fn processes<const N: usize>(links: [(u32, u32); N]) -> [ProcessInfo; N] {
        links.map(|(pid, parent_pid)| ProcessInfo {
            pid,
            parent_pid,
            name: format!("p{pid}"),
            exe_path: None,
        })
    }

    #[test]
    fn descendants_and_lineage_follow_the_parent_links() {
        let snapshot = processes([(100, 0), (110, 100), (120, 100), (130, 120), (200, 0)]);
        let tree = ProcessTree::new(&snapshot);

        assert_eq!(tree.with_descendants(&[100]), [100, 110, 120, 130]);
        assert_eq!(tree.with_descendants(&[120, 200]), [120, 130, 200]);
        assert_eq!(tree.lineage(130), [130, 120, 100]);
    }

    #[test]
    fn a_parent_that_ended_still_links_its_children() {
        let snapshot = processes([(11, 10), (12, 10)]);
        let tree = ProcessTree::new(&snapshot);

        assert_eq!(tree.lineage(11), [11, 10]);
        assert_eq!(tree.with_descendants(&[10]), [10, 11, 12]);
        assert!(tree.get(10).is_none());
    }

    #[test]
    fn a_cycle_in_the_links_does_not_trap_a_walk() {
        let snapshot = processes([(1, 2), (2, 1), (3, 1), (4, 4)]);
        let tree = ProcessTree::new(&snapshot);

        assert_eq!(tree.lineage(1), [1, 2]);
        assert_eq!(tree.lineage(4), [4]);
        assert_eq!(tree.with_descendants(&[2]), [1, 2, 3]);
    }
}
