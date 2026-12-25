use crate::fast_hash::FxHashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub id: usize,
    pub chunks: Vec<(i32, i32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionGroup {
    pub regions: Vec<Region>,
    pub total_chunks: usize,
}

struct UnionFind {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl UnionFind {
    fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
            rank: vec![0; len],
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        if self.rank[ra] < self.rank[rb] {
            self.parent[ra] = rb;
        } else if self.rank[ra] > self.rank[rb] {
            self.parent[rb] = ra;
        } else {
            self.parent[rb] = ra;
            self.rank[ra] += 1;
        }
    }
}

pub fn plan_regions(chunks: &[(i32, i32)], buffer_chunks: i32) -> Vec<Region> {
    if chunks.is_empty() {
        return Vec::new();
    }
    let reach = buffer_chunks.max(0);
    let mut index = FxHashMap::with_capacity_and_hasher(chunks.len(), Default::default());
    for (i, &pos) in chunks.iter().enumerate() {
        index.insert(pos, i);
    }

    let mut uf = UnionFind::new(chunks.len());
    for (i, &(x, z)) in chunks.iter().enumerate() {
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                if dx == 0 && dz == 0 {
                    continue;
                }
                if let Some(&j) = index.get(&(x + dx, z + dz)) {
                    uf.union(i, j);
                }
            }
        }
    }

    let mut root_to_region = FxHashMap::default();
    let mut regions: Vec<Region> = Vec::new();
    for (i, &pos) in chunks.iter().enumerate() {
        let root = uf.find(i);
        let region_idx = *root_to_region.entry(root).or_insert_with(|| {
            let id = regions.len();
            regions.push(Region {
                id,
                chunks: Vec::new(),
            });
            id
        });
        regions[region_idx].chunks.push(pos);
    }
    regions
}

pub fn balance_groups(mut regions: Vec<Region>, max_lanes: usize) -> Vec<RegionGroup> {
    if regions.is_empty() || max_lanes == 0 {
        return Vec::new();
    }
    let lane_count = regions.len().min(max_lanes);
    regions.sort_by(|a, b| b.chunks.len().cmp(&a.chunks.len()).then_with(|| a.id.cmp(&b.id)));

    let mut groups: Vec<RegionGroup> = (0..lane_count)
        .map(|_| RegionGroup {
            regions: Vec::new(),
            total_chunks: 0,
        })
        .collect();

    for region in regions {
        let lightest = groups
            .iter()
            .enumerate()
            .min_by_key(|(_, g)| g.total_chunks)
            .map(|(idx, _)| idx)
            .unwrap_or(0);
        groups[lightest].total_chunks += region.chunks.len();
        groups[lightest].regions.push(region);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_distant_clusters_and_merges_within_buffer() {
        let chunks = vec![
            (0, 0),
            (1, 0),
            (2, 1),
            (10, 10),
            (12, 10),
            (20, 20),
        ];
        let regions = plan_regions(&chunks, 2);
        assert_eq!(regions.len(), 3);
        assert_eq!(regions[0].chunks, vec![(0, 0), (1, 0), (2, 1)]);
        assert_eq!(regions[1].chunks, vec![(10, 10), (12, 10)]);
        assert_eq!(regions[2].chunks, vec![(20, 20)]);
    }

    #[test]
    fn buffer_zero_keeps_every_chunk_separate() {
        let chunks = vec![(0, 0), (1, 0), (0, 1)];
        let regions = plan_regions(&chunks, 0);
        assert_eq!(regions.len(), 3);
    }

    #[test]
    fn balances_regions_across_lanes_by_chunk_count() {
        let chunks = vec![
            (0, 0),
            (0, 1),
            (0, 2),
            (0, 3),
            (10, 10),
            (10, 11),
            (20, 20),
            (30, 30),
        ];
        let regions = plan_regions(&chunks, 1);
        let groups = balance_groups(regions, 2);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].total_chunks, 4);
        assert_eq!(groups[1].total_chunks, 4);
    }
}
