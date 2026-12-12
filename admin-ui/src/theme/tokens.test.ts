import { describe, expect, it } from 'vitest';
import { theme as antdTheme } from 'antd';
import {
  BRAND_COLOR,
  darkTheme,
  getThemeForMode,
  lightTheme,
} from './tokens.ts';

describe('tokens de marca admin-theme', () => {
  it('define el color primario verde/teal de marca en claro y oscuro', () => {
    expect(BRAND_COLOR).toBe('#0d9488');
    expect(lightTheme.token?.colorPrimary).toBe('#0d9488');
    expect(darkTheme.token?.colorPrimary).toBe('#0d9488');
    expect(lightTheme.token?.colorInfo).toBe('#0d9488');
    expect(darkTheme.token?.colorInfo).toBe('#0d9488');
  });

  it('aplica radio, tipografía system-ui y altura de control', () => {
    expect(lightTheme.token?.borderRadius).toBe(8);
    expect(lightTheme.token?.fontFamily).toContain('system-ui');
    expect(lightTheme.token?.controlHeight).toBeGreaterThan(0);
  });

  it('el tema oscuro usa darkAlgorithm y el claro no', () => {
    expect(darkTheme.algorithm).toBe(antdTheme.darkAlgorithm);
    expect(lightTheme.algorithm).toBeUndefined();
    expect(getThemeForMode('dark')).toBe(darkTheme);
    expect(getThemeForMode('light')).toBe(lightTheme);
  });

  it('incluye overrides de componentes Layout/Menu/Card/Button', () => {
    expect(lightTheme.components?.Menu?.itemBorderRadius).toBeDefined();
    expect(lightTheme.components?.Layout?.headerHeight).toBeDefined();
    expect(lightTheme.components?.Card?.headerFontSize).toBeDefined();
    expect(darkTheme.components?.Menu?.itemBorderRadius).toBeDefined();
  });
});
