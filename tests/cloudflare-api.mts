import assert from "node:assert/strict";
import {
	createServer,
	type IncomingMessage,
	type ServerResponse,
} from "node:http";
import type { TestContext } from "node:test";
export type Policy = {
	id: string;
	name: string;
	alert_type: string;
	description: string;
	enabled: boolean;
	filters: { product: string[]; limit: string[] } | undefined;
	mechanisms: { email: { id: string }[] };
};

export async function serve(
	t: TestContext,
	exists: boolean,
	policies?: Policy[],
): Promise<{ account: string; port: number; requests: string[] }> {
	const account = "a".repeat(32);
	const domain = {
		id: "b".repeat(32),
		hostname: "sakashita.yasunobu.dev",
		service: "yasunobu-homepage",
		zone_id: "c".repeat(32),
		enabled: true,
		previews_enabled: false,
	};
	const requests: string[] = [];
	function handle(req: IncomingMessage, res: ServerResponse): void {
		assert.ok(req.url && req.method);
		const u = new URL(req.url, "http://localhost");
		const path = `/accounts/${account}/workers/domains`;
		const base = `/accounts/${account}/alerting/v3/policies`;
		const match =
			policies &&
			(u.pathname === base
				? policies
				: policies.find(
						(p: Policy): boolean => u.pathname === `${base}/${p.id}`,
					));
		const list =
			u.pathname === path && u.searchParams.get("hostname") === domain.hostname;
		requests.push(req.method);
		const ok = Boolean(match) || list || u.pathname === `${path}/${domain.id}`;
		res.writeHead(ok ? 200 : 404, { "content-type": "application/json" });
		res.end(
			JSON.stringify({
				success: ok,
				result: match ?? (list ? (exists ? [domain] : []) : domain),
				errors: [],
				messages: [],
			}),
		);
	}
	const server = createServer(handle);
	await new Promise<void>((r: () => void): void => {
		server.listen(0, "127.0.0.1", r);
	});
	const address = server.address();
	assert.ok(address && typeof address === "object");
	t.after((): void => {
		server.close();
	});

	return { account, port: address.port, requests };
}
