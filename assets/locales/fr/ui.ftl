# Chaînes de l'interface. Le balisage utilise des crochets ; { } appartient à Fluent.

iron-price = Le prix du [term=iron_price]fer[/term] monte[icon=iron/] de [b][gold]+{ $pct } %[/gold][/b].
iron-price-breakdown = Demande militaire [green]+{ $military } %[/green], [term=road_danger]routes dangereuses[/term] [red]+{ $roads } %[/red].
    .tooltip = [b]Fer[/b] : utilisé par les forgerons et les armées.
stock = { $count ->
    [one] Il reste [b]une[/b] caisse de [icon=wheat/]blé.
   *[other] Il reste [b]{ $count }[/b] caisses de [icon=wheat/]blé.
}
greeting = Bienvenue, { $name } ! Votre bourse contient [icon=gold/] [b]{ $gold }[/b].

# Infobulles des termes : `tooltip-<valeur du terme>`.
tooltip-iron_price = [b]Fer[/b] : utilisé par les forgerons et les armées. Son prix suit la guerre.
tooltip-road_danger = [b]Routes[/b] : les brigands rendent chaque voyage [red]plus risqué[/red].
tooltip-wheat = [b]Blé[/b][icon=wheat/] : le pain de la ville, vendu à la caisse.

# Affichage tête haute de l'exemple `fluent-yarn`.
hud-title = [b]Marché de Valdor[/b]
hud-purse = Bourse : [b][gold]{ $gold }[/gold][/b][icon=gold/]
hud-help = [small][b]L[/b] : langue   [b]R[/b] : reparler au marchand[/small]
