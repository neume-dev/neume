//! Portable group membership and its resolved contribution to mixer tracks.

/// Borrowed group fields needed to resolve track membership.
#[derive(Clone, Copy)]
pub struct GroupMembership<'a> {
    /// Group name used in membership links.
    pub name: &'a str,
    /// Track or group names listed in authored order.
    pub members: &'a [String],
    /// Whether the group has its own summed bus.
    pub submix: bool,
}

/// Group mixer controls that can change without changing membership.
#[derive(Clone, Copy, Debug, Default)]
pub struct GroupControls {
    /// Group fader in decibels.
    pub volume_db: f32,
    /// Group pan in `[-1, 1]`.
    pub pan: f32,
    /// Group mute propagated to member tracks.
    pub mute: bool,
    /// Group solo propagated to member tracks.
    pub solo: bool,
}

/// Resolved group influence on one track in mixer order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackGroupState {
    /// Accumulated VCA fader in decibels, excluding submix faders.
    pub vca_gain_db: f32,
    /// Accumulated VCA pan clamped to `[-1, 1]`.
    pub vca_pan: f32,
    /// Whether a group in the membership traversal mutes this track.
    pub ancestor_mute: bool,
    /// Whether a group in the membership traversal solos this track.
    pub ancestor_solo: bool,
    /// Group index receiving this track's post-fader contribution.
    pub submix_owner: Option<usize>,
}

/// Group-resolution failures.
#[derive(Debug, thiserror::Error)]
pub enum GroupError {
    /// A group's member name does not match any track or group.
    #[error("group `{group}` references unknown member `{member}`")]
    UnknownMember {
        /// Group that named the missing member.
        group: String,
        /// Missing member name.
        member: String,
    },
    /// A cycle was detected in the group membership graph.
    #[error("circular group membership starting at `{start}`")]
    CircularGroup {
        /// First group in the detected cycle.
        start: String,
    },
}

/// Prepared routing and control membership in mixer-track order.
///
/// Track names take precedence over group names. When several paths reach a
/// track, the last traversal supplies its VCA values and mute and solo flags
/// accumulate across paths. Only submix membership assigns a submix owner.
pub struct PreparedGroupTopology {
    tracks: Vec<TrackMembership>,
}

#[derive(Clone, Default)]
struct TrackMembership {
    vca_path: Vec<usize>,
    flag_groups: Vec<usize>,
    submix_owner: Option<usize>,
}

struct PathGroup<'a> {
    index: usize,
    group: GroupMembership<'a>,
}

impl PreparedGroupTopology {
    /// Prepare membership in the supplied track and group order.
    ///
    /// # Errors
    ///
    /// Returns an error for a cycle or an unresolved member name.
    pub fn prepare<'a>(
        track_names: &(impl ExactSizeIterator<Item = &'a str> + Clone),
        groups: &(impl Iterator<Item = GroupMembership<'a>> + Clone),
    ) -> Result<Self, GroupError> {
        let mut tracks = vec![TrackMembership::default(); track_names.len()];
        let mut path = Vec::new();
        for (index, group) in groups.clone().enumerate() {
            collect_tracks(track_names, groups, index, group, &mut tracks, &mut path)?;
        }
        Ok(Self { tracks })
    }

    /// Write current group controls to preallocated per-track mixer state.
    ///
    /// Supply controls in the group order used for preparation. Membership
    /// and bus ownership are reused without allocation or name lookup.
    ///
    /// # Panics
    ///
    /// Panics if the destination length differs from the prepared track count.
    pub fn apply_controls(
        &self,
        controls_at: impl Fn(usize) -> GroupControls,
        state: &mut [TrackGroupState],
    ) {
        assert_eq!(self.tracks.len(), state.len());
        for (track, state) in self.tracks.iter().zip(state) {
            *state = TrackGroupState {
                submix_owner: track.submix_owner,
                ..TrackGroupState::default()
            };
            for &index in &track.vca_path {
                let controls = controls_at(index);
                state.vca_gain_db += controls.volume_db;
                state.vca_pan = (state.vca_pan + controls.pan).clamp(-1.0, 1.0);
            }
            for &index in &track.flag_groups {
                let controls = controls_at(index);
                state.ancestor_mute |= controls.mute;
                state.ancestor_solo |= controls.solo;
            }
        }
    }
}

fn collect_tracks<'a>(
    track_names: &(impl Iterator<Item = &'a str> + Clone),
    groups: &(impl Iterator<Item = GroupMembership<'a>> + Clone),
    group_index: usize,
    group: GroupMembership<'a>,
    tracks: &mut [TrackMembership],
    path: &mut Vec<PathGroup<'a>>,
) -> Result<(), GroupError> {
    if path.iter().any(|entry| entry.group.name == group.name) {
        return Err(GroupError::CircularGroup {
            start: group.name.to_owned(),
        });
    }
    path.push(PathGroup {
        index: group_index,
        group,
    });

    for member in group.members {
        if let Some(index) = track_names.clone().position(|name| name == member) {
            let track = &mut tracks[index];
            track.vca_path.clear();
            for entry in path.iter() {
                if !entry.group.submix {
                    track.vca_path.push(entry.index);
                }
                if !track.flag_groups.contains(&entry.index) {
                    track.flag_groups.push(entry.index);
                }
            }
            if group.submix {
                track.submix_owner = Some(group_index);
            }
        } else if let Some((child_index, child)) = groups
            .clone()
            .enumerate()
            .find(|(_, child)| child.name == member)
        {
            collect_tracks(track_names, groups, child_index, child, tracks, path)?;
        } else {
            return Err(GroupError::UnknownMember {
                group: group.name.to_owned(),
                member: member.clone(),
            });
        }
    }
    path.pop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group<'a>(name: &'a str, members: &'a [String]) -> GroupMembership<'a> {
        GroupMembership {
            name,
            members,
            submix: false,
        }
    }

    #[test]
    fn submix_owns_the_track_and_only_vca_values_flow_through_the_membership_path() {
        let leaf = ["voice".to_owned()];
        let parent = ["band".to_owned()];
        let mut band = group("band", &leaf);
        band.submix = true;
        let mut controls = [
            GroupControls {
                volume_db: -30.0,
                pan: -0.8,
                mute: true,
                solo: false,
            },
            GroupControls {
                volume_db: -3.0,
                pan: 0.75,
                solo: true,
                mute: false,
            },
        ];
        let topology = PreparedGroupTopology::prepare(
            &["voice", "outside"].into_iter(),
            &[band, group("controller", &parent)].into_iter(),
        )
        .unwrap();
        let mut result = std::array::from_fn::<_, 2, _>(|_| TrackGroupState::default());
        topology.apply_controls(|index| controls[index], &mut result);
        assert_eq!(
            result,
            [
                TrackGroupState {
                    vca_gain_db: -3.0,
                    vca_pan: 0.75,
                    ancestor_mute: true,
                    ancestor_solo: true,
                    submix_owner: Some(0),
                },
                TrackGroupState::default(),
            ],
        );
        controls.fill(GroupControls::default());
        topology.apply_controls(|index| controls[index], &mut result);
        assert_eq!(
            result,
            [
                TrackGroupState {
                    submix_owner: Some(0),
                    ..TrackGroupState::default()
                },
                TrackGroupState::default(),
            ],
        );
    }

    #[test]
    fn later_vca_path_clamps_pan_at_every_step_and_keeps_other_path_flags() {
        let leaf = ["voice".to_owned()];
        let middle = ["inner".to_owned()];
        let root = ["middle".to_owned()];
        let mut submix = group("bus", &leaf);
        submix.submix = true;
        let topology = PreparedGroupTopology::prepare(
            &["voice"].into_iter(),
            &[
                submix,
                group("inner", &leaf),
                group("middle", &middle),
                group("root", &root),
            ]
            .into_iter(),
        )
        .unwrap();
        let controls = [
            GroupControls {
                mute: true,
                ..GroupControls::default()
            },
            GroupControls {
                volume_db: -3.0,
                pan: -0.25,
                ..GroupControls::default()
            },
            GroupControls {
                volume_db: -2.0,
                pan: 0.75,
                ..GroupControls::default()
            },
            GroupControls {
                volume_db: -1.0,
                pan: 0.75,
                solo: true,
                ..GroupControls::default()
            },
        ];
        let mut result = [TrackGroupState::default()];
        topology.apply_controls(|index| controls[index], &mut result);
        assert_eq!(
            result,
            [TrackGroupState {
                vca_gain_db: -6.0,
                vca_pan: 0.75,
                ancestor_mute: true,
                ancestor_solo: true,
                submix_owner: Some(0),
            }],
        );
    }

    #[test]
    fn unknown_members_and_cycles_report_the_authored_names() {
        let missing = ["missing".to_owned()];
        let self_link = ["loop".to_owned()];
        assert!(matches!(
            PreparedGroupTopology::prepare(&["voice"].into_iter(), &[group("band", &missing)].into_iter()),
            Err(GroupError::UnknownMember { group, member }) if group == "band" && member == "missing"
        ));
        assert!(matches!(
            PreparedGroupTopology::prepare(&["voice"].into_iter(), &[group("loop", &self_link)].into_iter()),
            Err(GroupError::CircularGroup { start }) if start == "loop"
        ));
        assert!(
            PreparedGroupTopology::prepare(
                &["loop"].into_iter(),
                &[group("loop", &self_link)].into_iter()
            )
            .is_ok()
        );
    }
}
