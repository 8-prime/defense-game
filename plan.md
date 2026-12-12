# Plan

Full design vision: [Defense Game Design Vision](https://claude.ai/artifact/X3yiKUzmwgu2V9vLfB7FaU)
## Phase 1: Smallest playable loop

2. **Hex grid basics**
   - [ ] Axial coordinates
   - [ ] Resource mapping hex coordinate → entity
   - [ ] World position ↔ hex conversion
   - [ ] Highlight the hex under the cursor with gizmo lines

3. **Placement on hexes**
   - [ ] Snap existing placement logic to hexes
   - [ ] Placeholder shapes per building type (colored cylinder or hex prism)
   - [ ] Mark hexes covered by the current enemy path as blocked

4. **Belts, version 0**
   - [ ] Straight belts with a direction
   - [ ] Factory spawns items onto its output belt
   - [ ] Items move along belts (progress per hex, hand-off, spacing)
   - [ ] Turret consumes items and fires once per item
   - Push only, one ammo type, no splitters, items as small spheres

5. **Hook up existing enemies**
   - [ ] Keep the existing Bezier path for now

6. **Playtest**
   - [ ] Is it satisfying to watch a turret fire because a belt feeds it?
   - [ ] Does running out of ammo create tension?

## Phase 2: After the loop works

7. Scrapper and the shared resource (damage now vs. resources later)
8. Belt turns and mergers, then pull routing and mixed ammo types
9. Flow-field enemies and hordes
10. Radar
11. Art: belt models and auto-tiling, industrial turrets, juice

## Skip for now

- Player avatar
- Belt models and auto-tiling
- Multiple ammo types, radar, phase tuning

## Resources

- [Red Blob Games: Hexagonal Grids](https://www.redblobgames.com/grids/hexagons/) (axial coordinates, pixel to hex, neighbors)
- [`hexx`](https://crates.io/crates/hexx) (hex grid crate with mesh helpers for placeholder hexes)
- Bevy `examples/gizmos/` (hex outlines and cursor highlight without models)
