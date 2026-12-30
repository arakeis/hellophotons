export const objects = {
  "m104-sombrero": {
    credit: "NASA/STScI/AURA",
    url: "https://images.nasa.gov/details/PIA15226",
  },
  "tete-de-cheval": {
    credit: "NASA/ESA/STScI",
    url: "https://images.nasa.gov/details/PIA16008",
  },
  m24: {
    credit: "Roberto Colombari · CC BY-SA 4.0",
    url: "https://commons.wikimedia.org/wiki/File:Messier_24_Colombari_crop_invert.jpg",
  },
  m46: {
    credit: "Chuck Ayoub · CC0",
    url: "https://commons.wikimedia.org/wiki/File:M46-star-cluster.png",
  },
  m57: {
    credit: "ESA/Webb, NASA, CSA, M. Barlow, N. Cox, R. Wesson · CC BY 4.0",
    url: "https://commons.wikimedia.org/wiki/File:Webb_captures_detailed_beauty_of_Ring_Nebula_%28NIRCam_image%29_%28weic2320b%29.jpg",
  },
  ngc6888: {
    credit: "Chuck Ayoub · CC0",
    url: "https://commons.wikimedia.org/wiki/File:NGC_6888.png",
  },
  ngc2359: {
    credit: "Kudoipenguin · CC BY 4.0",
    url: "https://commons.wikimedia.org/wiki/File:Thor%27s_Helmet.jpg",
  },
  ngc6302: {
    credit: "NASA, ESA and the Hubble SM4 ERO Team",
    url: "https://commons.wikimedia.org/wiki/File:NGC_6302_Hubble_2009.full.jpg",
  },
} as const;
export type ObjectId = keyof typeof objects;
export function isRelief(id: string): id is ObjectId {
  return Object.hasOwn(objects, id);
}
