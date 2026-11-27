#!/usr/bin/env python3
"""Compile canonical 1920x1080 UI contract JSON from P3R measurements and approved Q1-Q5 decisions."""

from __future__ import annotations

import argparse
import json
import pathlib
import subprocess
import sys


def load_json(path: pathlib.Path) -> dict:
    with path.open("r", encoding="utf-8") as fh:
        return json.load(fh)


def git_short_head(repo_dir: pathlib.Path) -> str:
    try:
        out = subprocess.check_output(
            ["git", "-C", str(repo_dir), "rev-parse", "--short", "HEAD"],
            stderr=subprocess.DEVNULL,
            text=True,
        )
        return out.strip()
    except Exception:
        return "unknown"


def build_contract(source_dir: pathlib.Path) -> dict:
    root = load_json(source_dir / "root-layout.json")
    skill = load_json(source_dir / "skill-layout.json")
    equip = load_json(source_dir / "equip-layout.json")
    item = load_json(source_dir / "item-layout.json")
    stats = load_json(source_dir / "stats-layout.json")
    system = load_json(source_dir / "system-layout.json")

    ref_repo = source_dir.parent.parent
    source_commit = git_short_head(ref_repo)

    return {
        "meta": {
            "schema": "p3r.ui-contract/1",
            "design_width": 1920,
            "design_height": 1080,
            "reference_fps": 60,
            "desktop_decisions": {
                "q1_entry_screen": "root_with_instant_type_to_skill",
                "q2_skill_layout_base": "item_layout_wide_list",
                "q3_five_screens": ["SKILL", "EQUIP", "ITEM", "STATUS", "SYSTEM"],
                "q4_six_hero_poses": True,
                "q5_lite_3d_mode": "3d_30fps_no_wave_optional_2d",
            },
            "parity": {
                "source_repo_name": "p3r-reload-menu",
                "source_commit": source_commit,
                "delta_tier": "B",
                "synced_items": [
                    "root_1920x1080_wedges_and_stencil_cursor",
                    "skill_wide_launcher_from_item_layout",
                    "equip_slot_and_group_layout",
                    "item_mpris_clipboard_layout",
                    "status_check_and_detail",
                    "system_top_and_config",
                    "skill_evoker_crosshair",
                    "desktop_hud_panel",
                ],
                "verification_status": "prototype-ready",
            },
        },
        "colors": {
            "white": root["colors"]["white"],
            "black": root["colors"]["black"],
            "unselected_cyan": root["colors"]["unselectedCyan"],
            "skill_cyan": skill["colors"]["skillUnselectedCyan"],
            "item_cyan": item["colors"]["usableCyan"],
            "selected_red": root["colors"]["selectedRed"],
            "cursor_pink": root["colors"]["cursorPink"],
            "top_num_grey": root["colors"]["topNumGrey"],
            "help_shadow": root["colors"]["helpShadow"],
            "navy_panel": equip["colors"]["navyPanel"],
            "pill_navy": equip["colors"]["pillNavy"],
            "top_blue_arc": system["colors"]["topBlueArc"],
            "config_board_navy": system["colors"]["configBoardNavy"],
            "grad_a_up": [1.0, 1.0, 1.0, 0.0],
            "grad_a_down": [0.0, 0.4039, 0.9412, 1.0],
            "grad_b_up": [0.0471, 0.7882, 1.0, 0.502],
            "water_light_a": [0.8275, 1.0, 1.0, 0.294],
            "water_light_b": [0.0, 0.8314, 0.9451, 0.196],
        },
        "typography": {
            "fonts_rel_dir": "raw/fonts/Xrd777/Font",
            "primary_otf": "FOT-SkipPro-E.otf",
            "fallback_otf": "Font_FOT-SkipStd-E.otf",
            "display_otf": "Amrys-Medium.otf",
            "italic_offset_px": 3.0,
            "min_clamp_px": 14.0,
            "overflow_policy": "single_line_hover_marquee",
            "marquee_gap_px": 48,
            "marquee_speed_px_s": 64,
            "marquee_initial_delay_ms": 550,
            "sizes_1080p": {
                "root_item_title": 56,
                "list_row": skill["skillList"]["nameFontSize"],
                "equip_row": equip["slotSelect"]["itemNameFontSize"],
                "desc_body": item["info"]["descFontSize"],
                "desc_line_height": item["info"]["descLineHeight"],
                "party_name": item["partyPanel"]["nameFontSize"],
                "sub_label": 22,
                "bumper_glyph": equip["slotSelect"]["bumperFontSize"],
                "keyhelp_label": 22,
            },
        },
        "curves": {
            "CurveUp1": {"type": "power-k", "k": 1.155},
            "CurveUp2": {"type": "hermite", "m0": 2.2403, "m1": 0.4957},
            "CurveUp3": {"type": "piecewise-bezier", "p1": 0.5381, "p2": 0.8162},
            "CurveDown1": {"type": "piecewise-bezier", "p1": 0.2272, "p2": 0.5085},
            "CurveDown2": {"type": "hermite", "m0": -0.3694, "m1": -0.6877},
            "EaseInOut": {"type": "hermite", "m0": 2.2649, "m1": 0.3927},
            "EaseOut1": {"type": "piecewise-bezier", "p1": 0.5639, "p2": 0.8337},
            "Sin180": {"type": "sin180"},
        },
        "camera": {
            "hfov_deg": root["backdrop"]["defaultFovDeg"],
            "vfov_deg": 21.52,
            "reference_aspect": 16.0 / 9.0,
            "poses": {
                "ROOT": {
                    "clip": "A_PC0051_UIA0002_BASE_CampTopLoop",
                    "hero_offset_px": [root["backdrop"]["heroOffsetX"], root["backdrop"]["heroOffsetY"]],
                },
                "SKILL": {
                    "clip": "A_PC0051_UIA0004_BASE_CampSkillLoop",
                    "hero_offset_px": [skill["backdrop"]["heroOffsetX"], skill["backdrop"]["heroOffsetY"]],
                },
                "EQUIP": {
                    "clip": equip["chara"]["loopAnim"],
                    "hero_offset_px": [equip["chara"]["offsetX"], equip["chara"]["offsetY"]],
                },
                "ITEM": {
                    "clip": "A_PC0051_UIA0006_BASE_CampItemLoop",
                    "hero_offset_px": [item["hero"]["offsetX"], item["hero"]["offsetY"]],
                    "render_mode": "itemSilhouette",
                },
                "STATUS": {
                    "clip": "A_PC0051_UIA0010_BASE_CampSTATUSLoop",
                    "hero_offset_px": [0, 0],
                },
                "SYSTEM": {
                    "clip": system["systemTop"]["hero"]["animLoop"],
                    "hero_offset_px": [system["systemTop"]["hero"]["offsetX"], system["systemTop"]["hero"]["offsetY"]],
                },
            },
        },
        "screens": {
            "root": {
                "left_white_strip": [
                    root["leftWhiteStrip"]["x"],
                    root["leftWhiteStrip"]["y"],
                    root["leftWhiteStrip"]["x"] + root["leftWhiteStrip"]["width"],
                    root["leftWhiteStrip"]["y"],
                    root["leftWhiteStrip"]["x"] + root["leftWhiteStrip"]["width"],
                    root["leftWhiteStrip"]["height"],
                    root["leftWhiteStrip"]["x"],
                    root["leftWhiteStrip"]["height"],
                ],
                "left_white_wedge": root["leftWhiteWedge"]["vertices"],
                "telemetry_box": {
                    "x": root["wallet"]["baseX"],
                    "y": root["wallet"]["baseY"] - 35,
                    "w": root["wallet"]["width"],
                    "h": root["wallet"]["height"],
                    "border_px": root["wallet"]["borderPx"],
                },
                "menu_group_origin": [root["menuGroupOrigin"]["x"], root["menuGroupOrigin"]["y"]],
                "items": [
                    {"id": "SKILL", "dx": 0, "dy": 0, "angle_deg": -28, "scale": 1.00, "help": "App Launcher & fcitx5"},
                    {"id": "EQUIP", "dx": 42, "dy": 96, "angle_deg": -18, "scale": 0.96, "help": "Audio, Display & Hardware"},
                    {"id": "ITEM", "dx": 22, "dy": 192, "angle_deg": -14, "scale": 0.95, "help": "Media & Clipboard"},
                    {"id": "STATUS", "dx": 64, "dy": 288, "angle_deg": -5, "scale": 0.96, "help": "System & Workspaces"},
                    {"id": "SYSTEM", "dx": 44, "dy": 388, "angle_deg": 8, "scale": 0.96, "help": "Theme, Tier & Session"},
                ],
                "timing": {
                    "enter_mask_frames": root["backdrop"]["charaEnterFrames"],
                    "item_stagger_frames": 2,
                    "cursor_white_delay_frames": 8,
                    "cursor_red_delay_frames": 10,
                },
            },
            "skill": {
                "layout_mode": "item_wide_app_launcher",
                "top_white_wedge": item["topWhiteWedge"]["vertices"],
                "pinned_panel": {
                    "start_y": item["partyPanel"]["startY"],
                    "row_pitch_y": item["partyPanel"]["rowPitchY"],
                    "row_height": item["partyPanel"]["rowHeight"],
                    "bar_right_top_x": item["partyPanel"]["barRightTopX"],
                    "bar_right_bot_x": item["partyPanel"]["barRightBotX"],
                },
                "list": {
                    "visible_rows": item["list"]["visibleRows"],
                    "start_y": item["list"]["startY"],
                    "row_pitch_y": item["list"]["rowPitchY"],
                    "row_height": item["list"]["rowHeight"],
                    "slant_step_x": item["list"]["slantStepX"],
                    "cursor_left_x": item["list"]["cursorLeftX"],
                    "cursor_right_x": item["list"]["cursorRightX"],
                    "cursor_red_height": item["list"]["cursorRedHeight"],
                    "cursor_red_top_offset": item["list"]["cursorRedTopOffset"],
                    "name_x": item["list"]["nameX"],
                    "scrollbar_x": item["list"]["scrollbarX"],
                    "scrollbar_y": item["list"]["scrollbarY"],
                    "scrollbar_width": item["list"]["scrollbarWidth"],
                    "scrollbar_height": item["list"]["scrollbarHeight"],
                    "scrollbar_skew_x": item["list"]["scrollbarSkewX"],
                },
                "info_y": item["info"]["badgeY"],
                "info_desc_x": item["info"]["descX"],
                "guide_y": item["helpBar"]["keyhelpY"] if "keyhelpY" in item["helpBar"] else 1010,
            },
            "equip": {
                "party_list_siro_ita": equip["polygons"]["partyListSiroIta"],
                "slot_ao_ita": equip["polygons"]["slotAoIta"],
                "slot_siro_ita": equip["polygons"]["slotSiroIta"],
                "slot_selected_bar": equip["polygons"]["slotSelectedBar"],
                "slot_selected_red_border": equip["polygons"]["slotSelectedRedBorder"],
                "row_y0": equip["slotSelect"]["rowY0"],
                "row_pitch_y": equip["slotSelect"]["rowPitch"],
                "row_height": equip["slotSelect"]["rowHeight"],
                "stagger_interval_frames": equip["constants"]["slotStaggerInterval"],
                "stagger_slide_dist_px": equip["constants"]["slotStaggerSlideDist"],
            },
            "item": {
                "top_white_wedge": item["topWhiteWedge"]["vertices"],
                "list": {
                    "visible_rows": item["list"]["visibleRows"],
                    "start_y": item["list"]["startY"],
                    "row_pitch_y": item["list"]["rowPitchY"],
                    "row_height": item["list"]["rowHeight"],
                    "slant_step_x": item["list"]["slantStepX"],
                    "cursor_left_x": item["list"]["cursorLeftX"],
                    "cursor_right_x": item["list"]["cursorRightX"],
                    "cursor_red_height": item["list"]["cursorRedHeight"],
                    "scrollbar_skew_x": item["list"]["scrollbarSkewX"],
                },
                "tabs": ["NOW PLAYING", "CLIPBOARD"],
            },
            "status": {
                "detail_rotation_deg": stats.get("constants", {}).get("detailRotationDeg", -11.45),
                "top_banner": stats.get("partyList", {}).get("topBanner", {}),
                "party_list": {
                    "start_y": stats["partyList"]["startY"],
                    "row_pitch_y": stats["partyList"]["rowPitchY"],
                    "row_height": stats["partyList"]["rowHeight"],
                    "bar_right_top_x": stats["partyList"]["barRightTopX"],
                    "bar_right_bot_x": stats["partyList"]["barRightBotX"],
                    "selected_bar_right_top_x": stats["partyList"]["selectedBarRightTopX"],
                    "selected_bar_right_bot_x": stats["partyList"]["selectedBarRightBotX"],
                    "top_banner": stats["partyList"]["topBanner"],
                    "center_circle": stats["partyList"]["centerCircle"],
                    "glass_cutout": stats["partyList"]["glassCutout"],
                    "shards": stats["partyList"].get("shards", []),
                },
                "character_detail": {
                    "left_white_card": stats["characterDetail"]["leftWhiteCardPolygon"],
                    "red_top_line": stats["characterDetail"]["redTopLinePolygon"],
                    "upper_black_bar": stats["characterDetail"]["upperBlackBarPolygon"],
                    "lower_black_bar": stats["characterDetail"]["lowerBlackBarPolygon"],
                    "dark_right_backdrop": stats["characterDetail"]["darkRightBackdropPolygon"],
                },
                "left_white_card": stats["characterDetail"]["leftWhiteCardPolygon"],
                "dark_right_backdrop": stats["characterDetail"]["darkRightBackdropPolygon"],
            },
            "system": {
                "menu_group_origin": [system["systemTop"]["menuGroupOrigin"]["x"], system["systemTop"]["menuGroupOrigin"]["y"]],
                "blue_arc": system["systemTop"]["blueArc"],
                "white_arc": system["systemTop"]["whiteArc"],
                "config": {
                    "search_enabled": True,
                    "blue_board": system["config"]["blueBoard"],
                    "white_board": system["config"]["whiteBoard"],
                    "config_plg": system["config"]["configPlg"],
                    "mp3_glow": system["config"]["mp3Glow"],
                    "shards": system["config"]["shards"],
                    "info": system["config"]["info"],
                    "list": {
                        "start_y": system["config"]["list"]["startY"],
                        "row_pitch_y": system["config"]["list"]["rowPitchY"],
                        "pill_left_x": system["config"]["list"]["pillLeftX"],
                        "pill_right_x": system["config"]["list"]["pillRightX"],
                        "detail_pill_right_x": system["config"]["list"]["detailPillRightX"],
                        "pill_height": system["config"]["list"]["pillHeight"],
                        "corner_radius": system["config"]["list"]["cornerRadius"],
                        "red_stripe_height": system["config"]["list"]["redStripeHeight"],
                        "slider_x": system["config"]["list"]["sliderX"],
                        "slider_width": system["config"]["list"]["sliderWidth"],
                    },
                },
                "config_row_y0": system["config"]["list"]["startY"],
                "config_row_pitch_y": system["config"]["list"]["rowPitchY"],
                "red_stripe_height": system["config"]["list"]["redStripeHeight"],
                "mp3_glow_pos": [system["config"]["mp3Glow"]["x"], system["config"]["mp3Glow"]["y"]],
            },
        },
        "vfx_primitives": {
            "skill_evoker_crosshair": {
                "kind": "evoker_radial_beams",
                "anchor": "makoto_evoker_trigger",
                "pivot_1080p": [948, 256],
                "count": 4,
                "base_angles_deg": [-132.0, -38.0, 48.0, 140.0],
                "ray_lengths_px": [520, 620, 740, 260],
                "ray_base_width_px": 7.0,
                "ray_tip_width_px": 1.2,
                "rotation_delta_deg": 18.0,
                "direction": "cw",
                "curve": "CurveUp2",
                "switch_duration_frames_60fps": 12,
                "idle_uim_asset": "UIM_UI_Camp_Skill_Gun_Loop",
                "idle_loop_frames": 201,
                "color": [1.0, 1.0, 1.0, 0.94],
            },
            "root_stencil_cursor": {
                "kind": "dual_triangle_stencil",
                "white_fill": [1.0, 1.0, 1.0, 1.0],
                "pink_shadow": root["colors"]["cursorPink"],
                "selected_text_inside": root["colors"]["selectedRed"],
                "selected_text_outside": [0.0, 0.0, 0.0, 1.0],
            },
        },
        "desktop_ecosystem": {
            "mode": "p3r_field_hud_x_osu_lazer_overlays",
            "exclusive_zone_px": 0,
            "edge_toolbar": {
                "height_px": 42,
                "dwell_ms": 180,
                "reveal_ms": 160,
                "curve": "CurveUp2",
                "pinnable": True,
            },
            "field_calendar": {
                "anchor": "top_right",
                "auto_hide_fullscreen": True,
                "reference_frame": "000030.png",
            },
            "notification_drawer": {
                "anchor": "left",
                "title": "TODAY'S New Message",
                "includes_system_tray": True,
                "hotkey": "Super+N",
            },
            "now_playing_card": {
                "anchor": "bottom_right",
                "hotkey": "Super+M",
            },
            "peripheral_osd": {
                "auto_hide_ms": 1350,
                "channels": ["master", "music", "active_app"],
                "events": ["volume", "brightness", "workspace", "fcitx5_ime"],
            },
        },
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate data/p3r-ui-contract.json from P3R measurements.")
    parser.add_argument(
        "--source-dir",
        type=pathlib.Path,
        default=pathlib.Path.home() / "Projects/Apps/p3r-reload-menu/data/measurements",
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=pathlib.Path(__file__).resolve().parent.parent / "data/p3r-ui-contract.json",
    )
    args = parser.parse_args()

    contract = build_contract(args.source_dir.expanduser().resolve())
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(contract, indent=2) + "\n", encoding="utf-8")
    print(f"OK generated {args.out} (commit={contract['meta']['parity']['source_commit']})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
