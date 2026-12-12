import { useParams } from 'react-router-dom';
import PostEditor from './PostEditor.tsx';

export default function PostEdit() {
  const { id } = useParams();
  return <PostEditor postId={id} />;
}
