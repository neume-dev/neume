import { TestNetworkNoAppView } from '@atproto/dev-env';

const network = await TestNetworkNoAppView.create({ pds: { port: 2583 } });
for (const signal of ['SIGINT', 'SIGTERM']) {
  process.once(signal, async () => { await network.close(); });
}
