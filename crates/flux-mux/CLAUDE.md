# flux-mux

Tabs and panes, the model only, ported from the old
Flux's (which was 12,000 lines; a piece comes over when its step
does). A `Mux` holds every `Tab` in the sidebar's order and which
is in front. A new tab goes to the end, comes in front, and starts
in the folder of the tab that was in front; a closed tab gives way
to the one that takes its place, else the new last; next and
previous go round the list; 64 tabs is the most (`TabsFull`). A
`Tab` has an id that outlives its place in the list, its panes,
how its room is shared among them, and which has the focus; it is
called by the pane in focus. A `Pane` is a place and no more: a
`PaneId`, its own for as long as it is open and never used again,
and the one fact every pane has, its folder, where its shell will
start and what it is called by (`~`, the folder's name). What
fills a pane (a shell, later a diff or a file) is not the mux's:
that is kept outside it, by the id (Matt, 2026-12-20), in the
engine's `Contents`. The old
Flux's pane held its shell, its program and its activity, and
none of that is ported here. How the room is shared is the old
Flux's tree (`tree.rs`): a pane, or a split `Across` or `Down`
into two sides that each are one of these, holding ids only. A
split has a `ratio`, its first side's share of the room less the
gap: even when made, and from a twentieth to nineteen twentieths
once its gap is dragged (`divider.rs`, the old Flux's, with its
tests). A `Divider` is a gap taken hold of (`Tab::divider_at`),
named by the pane just before it and the pane just after, so it
is the same gap while panes elsewhere change and `Gone` once
those two have no split between them; it keeps how far into the
gap the press was, so the gap does not jump to the pointer.
`Mux::move_divider` gives that one split the ratio that puts its
gap under the pointer, as far as leaves each pane the floor it is
handed (a split inside a side keeps its own ratio, and sets that
side's least), and says `Moved`, `Stayed` or `Gone`. A ratio is
not saved: that waits for saved layouts.
`Mux::split` cuts the pane in focus, of the tab in front, in half:
the new pane goes on its right or below, starts in its folder and
takes the focus. `Mux::close_pane` gives a closed pane's room to
the other side of its split and the focus to the pane after it,
else the one before; a tab's only pane takes the tab with it.
`Mux::close_pane_by_id` closes any pane, of the tab in front or
of one behind, by the same rule (`Tab::close`, which
`close_pane` goes through too): the focus moves only if it was
that pane's, a tab's only pane takes its tab with it, and an id
no tab holds changes nothing. It is for a pane whose shell could
not be started, as two more are. `Mux::holds_one_pane` says
whether one pane is all there is, the only pane of the only tab.
`Mux::put_back` puts the tab in front and the pane in focus back
as they were: the tab named comes in front and the pane named is
given its focus; a tab that has gone changes nothing, and a pane
that is no longer that tab's leaves its focus where closing put
it.
The focus moves by `Mux::focus_toward` (`toward.rs`, the old
Flux's rule: to the pane whose middle is nearest that way in the
room given, a step sideways counting double, and of two as near
the first) and by `Mux::focus_pane`, to a pane of the tab in front
by its id.
`Tab::pane_ids` lists a tab's panes as they lie, for whoever
keeps something by a pane's id and has no room to lay them out
in. `Tab::places` says where each pane is in a room, and `Tab::gaps`
where the 14 points left between two sides are (a `Gap`: its rect
and its `Axis`). A split is refused (`NoSplit`) where each half
of the pane in focus, as the panes lie in the room given, would
be under the floor it is handed: a pane too small to use is not
made (Matt, 2026-12-21). A tab holds 32 panes at most, as a
backstop: the old Flux held only a saved layout to that, and to
128 in all, which is dropped here as the size refuses long
before. The least a pane may be is its `floor` in every name (the
old Flux's `PaneFloor`); `least` is what a side of a split works
out to from it. Of Flux's crates it names only `flux-math`, and a
test keeps it from naming the window, the GPU or the views.
Its public tests are `tests/flux_mux_tests/`, a file for each
subject, that test among them (`seam.rs`). Most of its tests stay
at the foot of their files, as what they test is not public: the
tree, a gap's drag, the nearest pane, a `Tab`'s own changes, and
the number in a `PaneId` or a `TabId`, which most of `mux.rs`'s
name.
