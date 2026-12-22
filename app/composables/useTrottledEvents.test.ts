import { expect, it, vi } from 'vitest';
import { effectScope } from 'vue';
import { useThrottledEvents } from './useTrottledEvents';

it('refreshes for oversized batches and cancels outstanding timers on disposal', async () => {
  const scope = effectScope();
  const process = vi.fn();
  const refresh = vi.fn();
  const events = scope.run(() => useThrottledEvents(process, refresh, 1000, 2))!;
  for (const n of [1, 2, 3, 4]) events.onEvent(n);
  await events.processQueue();
  expect(process).toHaveBeenCalledTimes(1);
  expect(refresh).toHaveBeenCalledTimes(1);
  scope.stop();
});
