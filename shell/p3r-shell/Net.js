.pragma library
// What the bar says about the network. Pure; tested by shell/tests/net.test.mjs.

/** One line of `warp-cli -j -l status`; null for anything else it prints. */
function warpState(line) {
    let v;
    try {
        v = JSON.parse(line);
    } catch (e) {
        return null;
    }
    if (!v || typeof v.status !== "string")
        return null;
    const state = { Connected: "on", Connecting: "connecting" }[v.status] || "off";
    return { state: state, healthy: state === "on" && !/unhealthy/i.test(String(v.reason)) };
}

/** `n`: radio, name (of the Wi-Fi in use, or ""), strength 0..1, wired, internet ("full", "limited", "portal", "none",
    "unknown"), warp (as above, or null on a machine without it). */
function describe(n) {
    const linked = n.name !== "" || n.wired, warp = n.warp ? n.warp.state : "";
    const say = (key, name, line) => ({
        key: key,
        name: name,
        line: line,
        warp: warp,
        trouble: key !== "ok" && key !== "radio-off",
        bars: n.name === "" ? 0 : Math.max(1, Math.min(4, Math.ceil(n.strength * 4)))
    });
    if (!linked)
        return n.radio ? say("none", "No network", "Not connected") : say("radio-off", "Wi-Fi off", "");
    const name = n.name || "Cable";
    if (n.internet === "portal")
        return say("portal", name, "Sign in");
    if (warp === "connecting")
        return say("warp", name, "WARP connecting");
    // NetworkManager's own check often does not pass through the tunnel, so behind WARP only WARP's answer counts.
    const reaches = warp === "on" ? n.warp.healthy : n.internet !== "limited" && n.internet !== "none";
    if (!reaches)
        return say("no-internet", name, "No internet");
    return say("ok", name, warp === "" ? "" : warp === "on" ? "WARP on" : "WARP off");
}

/** The message for a trouble that lasts. */
function news(d) {
    if (d.trouble)
        return {
            title: { none: "No network", portal: "This network wants a sign-in", warp: "WARP cannot connect" }[d.key] || "No internet",
            body: { portal: "Open the browser to sign in.", none: "Super+W shows the networks in reach." }[d.key] || d.name + ". Super+W shows the connections."
        };
    return { title: "Connected again", body: d.name + (d.line ? ", " + d.line : "") };
}
