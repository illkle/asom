import { mountSuspended } from '@nuxt/test-utils/runtime';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { flushPromises } from '@vue/test-utils';
import { Storage } from 'happy-dom';
import { afterEach, expect, it, vi } from 'vitest';
import CheckUpdates from './CheckUpdates.vue';

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

it('remembers the selected channel and ignores a late response from the previous one', async () => {
  vi.stubGlobal('localStorage', new Storage());
  const stable = Promise.withResolvers<unknown>();
  const commands = vi.fn((command: string, args?: unknown) => {
    if (command === 'plugin:app|version') return '0.2.14';
    if (command === 'c_check_update') {
      return (args as { channel: string }).channel === 'stable'
        ? stable.promise
        : { rid: 2, version: '0.2.15-canary.2' };
    }
  });
  mockIPC(commands);
  const wrapper = await mountSuspended(CheckUpdates, { attachTo: document.body });
  try {
    await wrapper.get('button').trigger('click');
    await flushPromises();
    const canary = document.querySelector<HTMLButtonElement>('[role="radio"][value="canary"]')!;
    canary.click();
    await flushPromises();
    expect(window.localStorage.getItem('asom-update-channel')).toBe('canary');
    stable.resolve({ rid: 1, version: '0.2.15' });
    await flushPromises();
    expect(document.body.textContent).toContain('Install 0.2.15-canary.2 and restart');
    expect(commands).toHaveBeenCalledWith('plugin:resources|close', { rid: 1 });
    expect(commands.mock.calls.some(([cmd]) => cmd.includes('download'))).toBe(false);
    document.querySelector<HTMLButtonElement>('[role="radio"][value="stable"]')!.click();
    await flushPromises();
    expect(window.localStorage.getItem('asom-update-channel')).toBe('stable');
    expect(document.body.textContent).toContain('Install 0.2.15 and restart');
    expect(commands).toHaveBeenCalledWith('plugin:resources|close', { rid: 2 });
    document.querySelector<HTMLButtonElement>('[aria-live="polite"] button')!.click();
    await flushPromises();
    expect(commands).toHaveBeenCalledWith(
      'plugin:updater|download_and_install',
      expect.objectContaining({ rid: 1 }),
    );
    expect(commands.mock.calls.at(-1)?.[0]).toBe('plugin:process|restart');
  } finally {
    wrapper.unmount();
  }
});
