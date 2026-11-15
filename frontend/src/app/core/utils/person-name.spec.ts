import { personDisplayName } from './person-name';

describe('personDisplayName', () => {
  it('compone apellidos y nombres en formato "Apellidos, Nombres"', () => {
    expect(personDisplayName('Ada', 'Lovelace')).toBe('Lovelace, Ada');
  });

  it('tolera valores nulos o vacíos', () => {
    expect(personDisplayName(null, 'Lovelace')).toBe('Lovelace');
    expect(personDisplayName('Ada', null)).toBe('Ada');
    expect(personDisplayName('  ', '  ')).toBe('—');
    expect(personDisplayName(null, undefined, 'Sin nombre')).toBe('Sin nombre');
  });
});
