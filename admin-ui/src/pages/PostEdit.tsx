import { useParams } from 'react-router-dom';

export default function PostEdit() {
  const { id } = useParams();
  return (
    <div>
      <h2>Editar post {id}</h2>
      <p>Editar un post (lote 2/3).</p>
    </div>
  );
}