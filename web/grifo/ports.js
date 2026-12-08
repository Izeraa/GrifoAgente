// Contrato das portas SVG. A chave é o nome exato da layer semântica.
const TREE_PORTS = {
  Porta_Entrada_Genealogica: {file:'ports/Genealogica_Entrada.svg',domain:'genealogical',direction:'in',side:'left',y:.28},
  Porta_Saida_Genealogica:   {file:'ports/Genealogica_Saida.svg',domain:'genealogical',direction:'out',side:'right',y:.28},
  Porta_Entrada_Logica:      {file:'ports/Logica_Entrada.svg',domain:'logical',direction:'in',side:'left',y:.72},
  Porta_Saida_Logica:        {file:'ports/Logica_Saida.svg',domain:'logical',direction:'out',side:'right',y:.72}
};
const TREE_PORT_SVGS = Object.create(null);

async function loadTreePorts(){
  for(const [layer,def] of Object.entries(TREE_PORTS)){
    const response=await fetch(def.file);
    if(!response.ok)throw new Error('Não foi possível carregar o SVG '+def.file);
    const source=await response.text();
    const xml=new DOMParser().parseFromString(source,'image/svg+xml');
    if(xml.querySelector('parsererror'))throw new Error('SVG inválido: '+def.file);
    const semanticLayer=xml.querySelector('[data-l="'+layer+'"]');
    const inkLabel=semanticLayer&&(
      semanticLayer.getAttributeNS('http://www.inkscape.org/namespaces/inkscape','label')
      ||semanticLayer.getAttribute('inkscape:label')
    );
    if(!semanticLayer||semanticLayer.id!==layer||inkLabel!==layer)
      throw new Error('Layer SVG ausente ou com nome incorreto: '+layer);
    const root=xml.documentElement;
    root.setAttribute('viewBox','0 0 256 210');
    root.setAttribute('width','38');root.setAttribute('height','38');
    const caption=xml.querySelector('[data-l="Identificacao"]');
    if(caption)caption.remove();
    TREE_PORT_SVGS[layer]=new XMLSerializer().serializeToString(root);
  }
}
