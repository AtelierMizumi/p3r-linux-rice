.pragma library
// Places, sizes and times of the title screen in a 1920x1080 frame, measured on the game's footage; the clock and the
// password are ours. scripts/build-title.py reads the object too, so it stays plain JSON.
var layout =
{
 "scenes": {"night": {"layers": ["sky", "clouds", "room"]}, "day": {"layers": ["sky", "blossom", "room"]}},
 "prompt": {"x": 110, "y": 413, "line": 157, "size": 206, "color": "#F0F0F0", "widths": [595, 392, 744], "pulseMs": 4200, "outMs": 800, "restMs": 700, "inMs": 400, "lean": 0.69},
 "bar": {"x": 0, "y": 260, "w": 98, "h": 475, "color": "#0000F0", "dayColor": "#0000BE"},
 "date": {"x": 110, "y": 252, "size": 52},
 "clock": {"x": 108, "y": 1012, "size": 118},
 "field": {"x": 1271, "y": 842, "w": 649, "h": 80, "right": 1727, "size": 88, "errorColor": "#E60028"},
 "roomClock": {"x": 1165, "y": 262, "size": 190, "lean": -0.105},
 "drift": {"layer": ["sky", "clouds"], "pxPerSecond": 4},
 "openMs": 460,
 "overscan": 64
};
