# Sécurité

## Principes

1. **Sécurité physique d'abord.** Une imprimante 3D chauffe à plus de 200 °C et se déplace.
   Takumi ne déclenche aucun mouvement, aucune chauffe ni aucune impression sans action
   explicite de l'utilisateur, ne relance jamais une impression après une déconnexion, et ne
   répète pas automatiquement une commande non idempotente.
2. **Respect du firmware.** Aucune modification du firmware, aucun contournement des
   protections thermiques ou mécaniques, aucune commande non documentée ou non validée.
3. **Local par défaut.** Aucun service exposé sur le réseau sans configuration explicite ;
   aucune dépendance obligatoire au cloud ; aucune télémétrie.
4. **Pas de G-code arbitraire depuis l'extérieur.** L'API locale (phase 6) n'offre que des
   outils typés et limités ; les opérations physiques exigent une confirmation humaine.
5. **La surveillance n'est pas une garantie.** Ni la caméra ni une analyse automatique ne
   permettent de laisser une imprimante sans surveillance.

## Données sensibles

- Le code d'accès de l'imprimante est stocké dans `~/.config/takumi/secrets.toml` (droits 0600),
  jamais journalisé, jamais affiché en clair après sa saisie, jamais versionné.
- Le réseau local entre Takumi et l'imprimante n'est pas chiffré (HTTP et TCP en clair, imposé
  par le firmware) : utiliser Takumi sur un réseau de confiance.

## Signaler un problème

Projet personnel : signaler tout problème de sécurité directement au mainteneur, sans
publication tant qu'une correction n'est pas disponible.
