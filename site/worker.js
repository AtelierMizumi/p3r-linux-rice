// Safari plays a film only from a server that answers with the part it asks for, and static assets come whole.
export default {
  async fetch(request, env) {
    const ask = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get("range") || "");
    const headers = new Headers(request.headers);
    headers.delete("range");
    const whole = await env.ASSETS.fetch(new Request(request, { headers }));
    const out = new Headers(whole.headers);
    out.set("accept-ranges", "bytes");
    if (request.method !== "GET" || whole.status !== 200 || !ask || (!ask[1] && !ask[2]))
      return new Response(whole.body, { status: whole.status, headers: out });
    const film = await whole.arrayBuffer(), size = film.byteLength;
    const from = ask[1] ? +ask[1] : Math.max(0, size - +ask[2]);
    const to = ask[1] && ask[2] ? Math.min(+ask[2], size - 1) : size - 1;
    out.delete("content-length");
    if (from > to) { out.set("content-range", `bytes */${size}`); return new Response(null, { status: 416, headers: out }); }
    out.set("content-range", `bytes ${from}-${to}/${size}`);
    return new Response(film.slice(from, to + 1), { status: 206, headers: out });
  },
};
