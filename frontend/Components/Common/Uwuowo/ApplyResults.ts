import { CharProfile } from "@/Stores/CharacterProfile";
import { UwuowoPiece } from "./UwuowoUtils";
import {
  change_tier,
  convert_apply_done_want,
} from "@/Components/Character/StatusInput/StatusInputUtil";
import { ADV_COLS, NUM_ADV_PIECES, PART2, WEAPON_ROW } from "@/Utils/Constants";
import {
  copied_ilevel,
  enter_preview,
  leave_preview,
  transfer_piece,
} from "@/Utils/Part2";
import { apply_done_want, row_level } from "@/Utils/StatusGrid";
import {
  grids_to_keyed,
  to_upgrade_key,
  UpgradeStatus,
} from "@/Utils/KeyedUpgrades";
import { grid_change_callback } from "@/Components/Character/CharWorkerUtils";

const part2_piece = (piece: UwuowoPiece) =>
  piece.part2
    ? { slot: piece.plus_n, ilevel: piece.ilevel || 0 }
    : transfer_piece(
        piece.tier,
        piece.plus_n,
        piece.adv,
        piece.sidereal_level === undefined
          ? null
          : { level: piece.sidereal_level, ilevel: piece.ilevel },
      );

// Once Part 2 is live: the new gear as it is. Gear from before as slot levels and new gear, neither
// going down, so a character not fetched since the update keeps what was typed.
function apply_slots(profile: CharProfile, results: UwuowoPiece[]) {
  const ilevels = results
    .slice(0, NUM_ADV_PIECES)
    .map((piece) => part2_piece(piece).ilevel);
  ilevels.push(copied_ilevel(ilevels[WEAPON_ROW]));
  const is_new = results[0].part2;
  profile.part2_ilevels = ilevels.map((ilevel, i) => {
    const old = profile.part2_ilevels?.[i] ?? 0;
    return is_new ? ilevel || old : Math.max(ilevel, old);
  });
  results.forEach((piece, row) => {
    const cells = profile.normal_grid[row];
    const level =
      row >= NUM_ADV_PIECES ? piece.plus_n : part2_piece(piece).slot;
    apply_done_want(
      is_new ? level : Math.max(level, row_level(cells, false)),
      cells.lastIndexOf(UpgradeStatus.Want) + 1,
      cells,
      true,
    );
  });
  profile.keyed_upgrades = grids_to_keyed(
    profile.normal_grid,
    profile.adv_grid,
    profile.keyed_upgrades,
    PART2,
  );
}

export function apply_results(
  target_profile: CharProfile,
  results: UwuowoPiece[],
  dont_run: boolean,
  class_name?: string,
  keep_tier?: boolean, // refresh: only switch to Serca once every piece is Serca, else keep the tier
) {
  if (class_name) target_profile.class_name = class_name;
  target_profile.fetched_at = Date.now();
  const weapon = results[WEAPON_ROW];
  target_profile.sidereal_level = weapon?.sidereal_level ?? null;
  target_profile.sidereal_ilevel =
    target_profile.sidereal_level === null ? null : weapon.ilevel;
  if (target_profile.part1 && !results[0].part2) {
    // the gear of a preview is what was fetched, seen through it again with the same wants
    leave_preview(target_profile);
    apply_results(target_profile, results, true, class_name, keep_tier);
    enter_preview(target_profile, target_profile.part2_wants);
    return grid_change_callback(dont_run);
  }
  if (target_profile.tier === PART2) {
    apply_slots(target_profile, results);
    return grid_change_callback(dont_run);
  }
  const old_tier: number = target_profile.tier;
  const main = results.slice(0, NUM_ADV_PIECES);
  // manual fetch: Serca once every piece is ready to transfer (+20 with adv +40, Serca or sidereal), else T4
  const new_tier: number = keep_tier
    ? main.every((x) => x.tier === 1)
      ? 1
      : old_tier
    : main.every(
          (x) =>
            x.tier === 1 ||
            x.sidereal_level !== undefined ||
            (x.plus_n >= 20 && x.adv >= 40),
        )
      ? 1
      : 0;
  // console.log(results, old_tier, new_tier);
  if (old_tier !== new_tier) {
    change_tier(target_profile, true);
  }

  const want_adv: { row: number; upgrade_index: number; diff: number }[] = [];
  for (let row = 0; row < results.length; row++) {
    // vambrace: Serca only, left alone on T4
    if (row === NUM_ADV_PIECES) {
      if (new_tier === 1) {
        apply_done_want(
          results[row].plus_n,
          target_profile.normal_grid[row].findLastIndex(
            (value) => value == UpgradeStatus.Want,
          ) + 1,
          target_profile.normal_grid[row],
          true,
        );
      }
      continue;
    }
    const want =
      results[row].tier === old_tier
        ? target_profile.normal_grid[row].findLastIndex(
            (value) => value == UpgradeStatus.Want,
          ) + 1
        : 0;
    if (results[row].tier !== new_tier) {
      // console.log(results[row].plus_n, want, results[row].tier, new_tier);
      convert_apply_done_want(
        new_tier === 1 ? 0 : 1, // the function expects actual changing, old_tier might not equal resuelts[row].tierw
        new_tier,
        // manual T4: a Serca piece counts as fully honed T4 (Serca +18 is T4 +25)
        !keep_tier && new_tier === 0 ? 18 : results[row].plus_n,
        want,
        target_profile.normal_grid[row],
        true,
      );
    } else {
      apply_done_want(
        results[row].plus_n,
        want,
        target_profile.normal_grid[row],
        true,
      );
    }

    if (new_tier === 0) {
      const upper =
        results[row].tier == 0 ? Math.floor(results[row].adv / 10) : 4;
      for (let col = 0; col < upper; col++) {
        target_profile.adv_grid[row][col] = UpgradeStatus.FetchedDone;
      }
      let non_done_start = upper;

      if (results[row].adv - Math.floor(results[row].adv / 10) * 10 > 0) {
        // console.log("upper", upper, non_done_start);
        target_profile.adv_grid[row][upper] = UpgradeStatus.Want;
        want_adv.push({
          row,
          upgrade_index: upper,
          // in-block progress as AdvancedDetails writes it: levels * 10 (+ xp / 10)
          diff: (results[row].adv % 10) * 10,
        });
        non_done_start += 1;
      }
      // console.log("non", non_done_start, want_adv);
      for (let col = non_done_start; col < ADV_COLS; col++) {
        // console.log("col", col);
        target_profile.adv_grid[row][col] =
          target_profile.adv_grid[row][col] === UpgradeStatus.Want
            ? UpgradeStatus.Want
            : UpgradeStatus.NotYet;
      }
    }
  }
  if (new_tier == 1) {
    for (let row = 0; row < NUM_ADV_PIECES; row++) {
      for (let col = 0; col < ADV_COLS; col++) {
        target_profile.adv_grid[row][col] = UpgradeStatus.FetchedDone;
      }
    }
    target_profile.keyed_upgrades = grids_to_keyed(
      target_profile.normal_grid,
      target_profile.adv_grid,
      target_profile.keyed_upgrades,
      target_profile.tier,
    );
  } else {
    target_profile.keyed_upgrades = grids_to_keyed(
      target_profile.normal_grid,
      target_profile.adv_grid,
      target_profile.keyed_upgrades,
      target_profile.tier,
    );

    for (let index = 0; index < want_adv.length; index++) {
      const key = to_upgrade_key(
        want_adv[index].row,
        want_adv[index].upgrade_index,
        false,
        0,
      );
      // a fresh array: default progress may be shared between upgrades
      const upgrade = target_profile.keyed_upgrades[key];
      const [, ...rest] = upgrade.adv_progress;
      upgrade.adv_progress = [want_adv[index].diff, ...rest];
    }
  }

  grid_change_callback(dont_run);
}
