import { ProhibitIcon, TargetIcon } from "@phosphor-icons/react";
import { useState } from "react";

import { IconButton, PresenceAvatar } from "@flow/components";
import { useT } from "@flow/lib/i18n";

type Props = {
  self?: boolean;
  clientId: number;
  userName: string;
  color: string;
  photoURL?: string;
  spotlightUserClientId?: number | null;
  onSpotlightUserSelect?: (clientId: number) => void;
  onSpotlightUserDeselect?: () => void;
};

const CollaborationCard: React.FC<Props> = ({
  self,
  clientId,
  userName,
  color,
  photoURL,
  spotlightUserClientId,
  onSpotlightUserSelect,
  onSpotlightUserDeselect,
}) => {
  const isSpotlighted = spotlightUserClientId === clientId;
  const t = useT();
  const [isHovered, setIsHovered] = useState(false);
  return (
    <div
      className="flex items-center gap-2 rounded-lg p-1 hover:bg-primary"
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}>
      <PresenceAvatar user={{ userName, color, photoURL }} size="md" />
      <div className="flex min-w-0 flex-col">
        <span className="truncate text-sm select-none dark:font-light">
          {userName}
        </span>
      </div>
      <div className="ml-auto">
        {isHovered && onSpotlightUserSelect && !isSpotlighted && !self && (
          <IconButton
            className="h-8"
            tooltipText={t("Spotlight User")}
            icon={<TargetIcon size={14} />}
            onClick={() => onSpotlightUserSelect(clientId)}
          />
        )}
        {isSpotlighted && onSpotlightUserDeselect && !self && (
          <IconButton
            className="h-8"
            tooltipText={t("Remove Spotlight")}
            icon={<ProhibitIcon size={14} />}
            onClick={onSpotlightUserDeselect}
          />
        )}
      </div>
    </div>
  );
};

export default CollaborationCard;
