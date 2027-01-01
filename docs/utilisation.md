[Sonara](../README.md) / Utilisation

# Relier une source Bluetooth à une sortie

[Enregistrer un favori, automatiser le routage et découvrir les serveurs](profils.md)

Ce guide décrit la fenêtre egui. Pour piloter les mêmes fonctions depuis un terminal, consultez le [guide CLI](cli.md).

La **source** est l’appareil qui envoie le son. La **sortie** est le périphérique qui le restitue. Par exemple, pour écouter une tablette sur un moniteur, choisissez la tablette en haut de la fenêtre et la sortie HDMI du moniteur en bas.

## 1. Préparer la sortie

Réglez le volume à un niveau faible pour la première écoute. Branchez la sortie ou connectez-la dans les paramètres du bureau. Sonara affiche les sorties que PipeWire rend disponibles et présélectionne la sortie système par défaut quand elle figure dans la liste.

| Destination | À vérifier |
| --- | --- |
| Enceintes intégrées ou prise jack | Le branchement peut changer le nom de la sortie active. Une prise jack peut apparaître comme « Headphones ». |
| Interface USB | Sélectionnez la sortie de l’interface et vérifiez sa molette de volume. |
| HDMI ou DisplayPort | Choisissez le bon écran et vérifiez qu’il possède des haut-parleurs ou une sortie audio. |
| Casque ou enceinte Bluetooth | Connectez la destination dans les réglages du bureau avant de la sélectionner dans Sonara. |
| Sortie virtuelle | Vérifiez dans le mixeur que le signal est ensuite envoyé vers une destination audible. |

Une liaison Bluetooth vers Bluetooth exige que la machine puisse recevoir et émettre en même temps. Si la lecture saccade, comparez avec une sortie filaire pour isoler la cause.

## 2. Sélectionner la source

Si l’appareil est déjà proposé dans **Source Bluetooth**, sélectionnez-le. Sinon, lancez une association.

1. Cliquez sur **+ Associer**. La fenêtre indique le nom du PC et le temps restant.
2. Dans les réglages Bluetooth de l’appareil source, choisissez le PC. Vous disposez de deux minutes pour lancer l’association.
3. Comparez les six chiffres. Si les codes correspondent, cliquez sur **Codes identiques** et confirmez sur l’autre appareil. Refusez toute demande inattendue.
4. Sélectionnez la source dans la liste. Si l’appareil propose un réglage « Audio multimédia », activez-le pour le PC.

Sonara liste les appareils appairés qui annoncent le profil d’émission A2DP sur l’adaptateur retenu. Un casque qui reçoit uniquement la musique apparaît parmi les sorties une fois connecté. Si la comparaison numérique échoue, utilisez le dialogue d’association du bureau.

**Autoriser…** accorde le statut de confiance BlueZ pour **tous les services Bluetooth de l’appareil**. Réservez ce choix aux appareils que vous reconnaissez. **Révoquer…** retire la confiance sans effacer l’appairage.

## 3. Lancer et modifier la lecture

Choisissez une **Sortie audio**, cliquez sur **Relier** puis lancez la musique depuis la source. Une fois la lecture active, le statut indique le codec lorsque PipeWire le fournit.

| Action | Effet |
| --- | --- |
| Choisir une autre sortie | Prépare la nouvelle sélection. La liaison suivie reste inchangée. |
| Cliquer sur **Relier** | Applique le choix et remplace la liaison suivie. |
| Cliquer sur **Reconnecter** | Redemande le profil A2DP d’une source suivie dont la connexion audio a été perdue. |
| Cliquer sur **Arrêter le suivi** | Laisse le flux sur sa sortie actuelle et cesse de réappliquer le choix. |
| Fermer Sonara | Termine le suivi. PipeWire peut continuer la lecture. |

Pour arrêter la musique, mettez en pause la source ou déconnectez-la. Sonara mémorise une seule liaison pendant l’exécution. Au prochain lancement, vérifiez la sélection avant de cliquer sur **Relier**.

[Comprendre les statuts et résoudre une panne →](depannage.md)
