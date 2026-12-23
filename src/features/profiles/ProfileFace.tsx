import { arcPath } from "../../components/core/coreGeometry";
import { PIN_MAX_LENGTH } from "../../constants/PIN";

const SEGMENT = 360 / PIN_MAX_LENGTH;
const GAP = 4;
const RADIUS = 142;

interface ProfileFaceProps {
  readonly initials: string;
  /** Nombre de chiffres du PIN déjà saisis ; `null` pour un profil sans PIN. */
  readonly digits: number | null;
}

/** Portrait d'un profil : ses initiales, et un anneau qui se remplit à chaque chiffre du PIN. */
export function ProfileFace({ initials, digits }: ProfileFaceProps) {
  return (
    <svg className="profile-face" viewBox="-180 -180 360 360" aria-hidden="true" focusable="false">
      <circle className="profile-face__halo" r={172} />
      {digits === null ? (
        <circle className="profile-face__segment" r={RADIUS} />
      ) : (
        Array.from({ length: PIN_MAX_LENGTH }, (_, index) => (
          <path
            key={index}
            className={
              index < digits
                ? "profile-face__segment profile-face__segment--lit"
                : "profile-face__segment"
            }
            d={arcPath(RADIUS, index * SEGMENT + GAP, (index + 1) * SEGMENT - GAP)}
          />
        ))
      )}
      <circle className="profile-face__disc" r={104} />
      <text className="profile-face__initials" y={24}>
        {initials}
      </text>
    </svg>
  );
}
