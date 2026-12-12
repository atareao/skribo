import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Switch } from 'antd';
import { describe, expect, it, vi } from 'vitest';
import FormField from './FormField.tsx';
import { renderWithProviders } from '../test/renderWithProviders.tsx';

describe('FormField', () => {
  it('asocia la etiqueta con el control vía htmlFor/id', () => {
    renderWithProviders(
      <FormField label="Nombre" htmlFor="campo-nombre">
        <input id="campo-nombre" />
      </FormField>,
    );

    expect(screen.getByLabelText('Nombre')).toBeInTheDocument();
    expect(screen.getByLabelText('Nombre')).toHaveAttribute('id', 'campo-nombre');
  });

  it('aplica la separación etiqueta↔control y entre campos desde los tokens', () => {
    renderWithProviders(
      <FormField label="Nombre" htmlFor="campo-nombre">
        <input id="campo-nombre" />
      </FormField>,
    );

    const label = screen.getByText('Nombre').closest('label');
    expect(label).not.toBeNull();
    expect(label?.style.fontWeight).toBe('500');

    // La fila etiqueta+ayuda (flex, space-between) asume el marginXS (8)
    // del tema por defecto de antd entre la etiqueta y el control.
    const row = label?.parentElement?.parentElement;
    expect(row?.style.display).toBe('flex');
    expect(row?.style.justifyContent).toBe('space-between');
    expect(row?.style.marginBottom).toBe('8px');

    // margin (16) del tema por defecto: separación vertical entre campos.
    expect(row?.parentElement?.style.marginBottom).toBe('16px');
  });

  it('muestra la ayuda al enfocar el icono, accesible por teclado y con color del tema', async () => {
    renderWithProviders(
      <FormField label="Nombre" htmlFor="campo-nombre" tooltip="Texto de ayuda útil">
        <input id="campo-nombre" />
      </FormField>,
    );

    const help = screen.getByLabelText(/ayuda sobre nombre/i);
    expect(help).toHaveAttribute('tabindex', '0');
    expect(help).toHaveAttribute('role', 'img');
    // Sin color hardcodeado en claro; el valor viene del token del tema.
    expect(help.style.color).not.toBe('');
    expect(help.style.color).not.toBe('rgba(0, 0, 0, 0.45)');

    help.focus();
    expect(help).toHaveFocus();
    expect(await screen.findByText('Texto de ayuda útil')).toBeInTheDocument();
  });

  it('marca el campo como requerido y renderiza el contenido extra', () => {
    renderWithProviders(
      <FormField
        label="Nombre"
        htmlFor="campo-nombre"
        required
        extra={<p>Mensaje extra</p>}
      >
        <input id="campo-nombre" />
      </FormField>,
    );

    expect(screen.getByText('*', { exact: false }).closest('[aria-hidden="true"]')).not.toBeNull();
    expect(screen.getByText('Mensaje extra')).toBeInTheDocument();
    // El asterisco (aria-hidden) no debe romper el nombre accesible.
    expect(screen.getByLabelText(/^Nombre/)).toBeInTheDocument();
  });

  it('clicar el icono de ayuda no activa el control asociado', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    renderWithProviders(
      <FormField label="Activado" htmlFor="campo-switch" tooltip="Texto de ayuda útil">
        <Switch id="campo-switch" aria-label="Activado" onChange={onChange} />
      </FormField>,
    );

    const help = screen.getByLabelText(/ayuda sobre activado/i);
    // El icono vive fuera del <label>: si estuviera dentro, el clic lo
    // reenviaría al control (htmlFor) y el Switch se alternaría.
    expect(help.closest('label')).toBeNull();

    const control = screen.getByLabelText('Activado');
    expect(control).toHaveAttribute('aria-checked', 'false');

    await user.click(help);

    expect(onChange).not.toHaveBeenCalled();
    expect(control).toHaveAttribute('aria-checked', 'false');
  });

  it('sin htmlFor no renderiza un label huérfano, usa un span', () => {
    const { container } = renderWithProviders(
      <FormField label="Imagen destacada">
        <div>Contenido del campo</div>
      </FormField>,
    );

    expect(container.querySelector('label')).toBeNull();
    const text = screen.getByText('Imagen destacada');
    expect(text.tagName).toBe('SPAN');
    // El <span> externo (sin htmlFor) lleva el estilo de la etiqueta.
    expect(text.parentElement?.tagName).toBe('SPAN');
    expect(text.parentElement?.style.fontWeight).toBe('500');
    expect(screen.getByText('Contenido del campo')).toBeInTheDocument();
  });
});
