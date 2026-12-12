# Chaînes de l'interface. Le balisage utilise des crochets ; { } appartient à Fluent.

iron-price = Le prix du [icon=iron/] [term=iron_price]fer[/term] monte de [b][gold]+{ $pct } %[/gold][/b].
iron-price-breakdown = Demande militaire [green]+{ $military } %[/green], [term=road_danger]routes dangereuses[/term] [red]+{ $roads } %[/red].
stock = { $count ->
    [0] Il ne reste [b]aucune[/b] caisse de [icon=wheat/] blé.
    [one] Il reste [b]une[/b] caisse de [icon=wheat/] blé.
   *[other] Il reste [b]{ $count }[/b] caisses de [icon=wheat/] blé.
}

# Infobulles des termes : `tooltip-<valeur du terme>`.
tooltip-iron_price = [b]Fer[/b] : utilisé par les forgerons et les armées. La guerre fait flamber son prix.
tooltip-road_danger = [b]Routes[/b] : les brigands rendent chaque voyage [red]plus risqué[/red].
tooltip-wheat = [icon=wheat/] [b]Blé[/b] : le pain de la ville, vendu à la caisse.

hud-title = [b]Marché de Valdor[/b]
hud-purse = Bourse : [icon=gold/] [b][gold]{ $gold }[/gold][/b]
hud-help = [small][b]L[/b] : langue   [b]R[/b] : reparler au marchand[/small]
