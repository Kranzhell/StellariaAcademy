export interface SchoolProfile {
  country_header: string;
  school_name: string | null;
  ministry_header: string;
  tax_id: string | null;
  dea_code: string | null;
  location: string | null;
  has_logo: boolean;
  updated_at: string;
}

export type SchoolProfileUpdate = Partial<
  Pick<
    SchoolProfile,
    'country_header' | 'school_name' | 'ministry_header' | 'tax_id' | 'dea_code' | 'location'
  >
>;
