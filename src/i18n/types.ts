export interface LocaleMeta {
  code: string;
  name: string;
  nativeName: string;
}

export interface LocaleBundle {
  _meta: LocaleMeta;
  [section: string]: unknown;
}

export interface LocaleOption {
  code: string;
  name: string;
  nativeName: string;
  isCustom: boolean;
}

export type TranslationParams = Record<string, string | number>;
