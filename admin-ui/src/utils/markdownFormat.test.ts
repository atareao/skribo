import { describe, expect, it } from 'vitest';
import { applyMarkdownFormat } from './markdownFormat';

describe('applyMarkdownFormat', () => {
  it('envuelve la selección en negrita y conserva la selección', () => {
    const result = applyMarkdownFormat('Hola mundo', { start: 5, end: 10 }, 'bold');
    expect(result.value).toBe('Hola **mundo**');
    expect(result.value.slice(result.selectionStart, result.selectionEnd)).toBe('mundo');
  });

  it('aplica cursiva', () => {
    const result = applyMarkdownFormat('Hola mundo', { start: 0, end: 4 }, 'italic');
    expect(result.value).toBe('*Hola* mundo');
    expect(result.value.slice(result.selectionStart, result.selectionEnd)).toBe('Hola');
  });

  it('inserta enlace conservando el texto seleccionado', () => {
    const result = applyMarkdownFormat('Hola mundo', { start: 5, end: 10 }, 'link');
    expect(result.value).toBe('Hola [mundo](url)');
    expect(result.value.slice(result.selectionStart, result.selectionEnd)).toBe('mundo');
  });

  it('prefija encabezado H2 en la línea', () => {
    const result = applyMarkdownFormat('Título', { start: 0, end: 6 }, 'h2');
    expect(result.value).toBe('## Título');
  });

  it('prefija lista', () => {
    const result = applyMarkdownFormat('uno\ndos', { start: 0, end: 7 }, 'list');
    expect(result.value).toBe('- uno\n- dos');
  });

  it('prefija cita', () => {
    const result = applyMarkdownFormat('cita', { start: 0, end: 4 }, 'quote');
    expect(result.value).toBe('> cita');
  });

  it('envuelve código inline', () => {
    const result = applyMarkdownFormat('usa foo aquí', { start: 4, end: 7 }, 'code');
    expect(result.value).toBe('usa `foo` aquí');
  });

  it('envuelve código multilinea como bloque', () => {
    const result = applyMarkdownFormat('a\nb', { start: 0, end: 3 }, 'code');
    expect(result.value).toBe('```\na\nb\n```');
  });

  it('inserta marcador de imagen', () => {
    const result = applyMarkdownFormat('texto', { start: 5, end: 5 }, 'image');
    expect(result.value).toBe('texto![alt](url)');
  });
});
